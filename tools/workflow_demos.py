"""Compile the released numerical Blyx demos and exercise their legacy and file inputs."""
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tarfile
import tempfile
import zipfile


def sha(data):
    return hashlib.sha256(data).hexdigest()


def command(argv, cwd, status=0):
    r = subprocess.run(argv, cwd=cwd, capture_output=True, timeout=300)
    if r.returncode != status:
        raise RuntimeError(f"{argv[0]} in {cwd.name} exited {r.returncode}: {r.stderr[-1600:]!r}")
    return r.stdout.replace(b"\r\n", b"\n"), r.stderr.replace(b"\r\n", b"\n")


def write_archive(path, files):
    if path.suffix == ".zip":
        with zipfile.ZipFile(path, "w", compression=zipfile.ZIP_DEFLATED) as archive:
            for name, source in sorted(files.items()):
                archive.write(source, name)
    else:
        with tarfile.open(path, "w:gz") as archive:
            for name, source in sorted(files.items()):
                archive.add(source, arcname=name, recursive=False)


def build_workflows(root, manifest, out, compiler, target, selected=None):
    version = manifest["version"]
    suffix = ".exe" if target == "windows-x64" else ""
    temp = root / "compiled-workflows"
    temp.mkdir()
    projects = [p for p in manifest["projects"] if not selected or p["slug"] in selected]
    if not projects or selected and len(projects) != len(selected):
        raise ValueError("Unknown project filter")

    def compile_one(project):
        slug = project["slug"]
        vendor = root / "vendor" / slug
        directory = temp / slug
        directory.mkdir()
        exe = directory / (slug + suffix)
        command([compiler, "build", "workflow_cli.blyx", "-o", exe], vendor)
        original, err = command([exe], directory)
        assert not err and original == (vendor / "expected/command.txt").read_bytes().replace(b"\r\n", b"\n"), slug
        if project["distribution"] == "bundle":
            help_text, err = command([exe, "--help"], directory)
            assert b"Usage:" in help_text and not err, slug
        standard, err = command([exe, "--batch-file", vendor / "batch_sample.tsv"], directory)
        assert not err, slug
        reordered, err = command([exe, "--batch-file", vendor / "window_sample.tsv"], directory)
        assert not err and reordered == standard and sha(reordered) == project["batchSha256"], slug
        if manifest.get("utf8Bom"):
            marked = directory / "window-bom.tsv"
            marked.write_bytes(b"\xef\xbb\xbf" + (vendor / "window_sample.tsv").read_bytes())
            marked_output, err = command([exe, "--batch-file", marked], directory)
            assert not err and marked_output == reordered, slug
        lines = (vendor / "window_sample.tsv").read_text(encoding="utf-8").splitlines()
        mixed = directory / "mixed.tsv"
        mixed.write_bytes(("\r\n".join([lines[0], lines[1], "x", lines[2]]) + "\r\n").encode())
        observed, _ = command([exe, "--batch-file", mixed], directory, 1)
        got = observed.splitlines()
        valid = reordered.splitlines()
        assert len(got) == 3 and got[0] == valid[0] and got[-1] == valid[1].replace(b"3\t", b"4\t", 1), slug
        stdout, stderr = command([exe, "--batch-file", directory / "missing.tsv"], directory, 2)
        assert not stdout and b"not found" in stderr, slug
        stdout, stderr = command([exe, "--batch-file"], directory, 2)
        assert not stdout and b"--batch-file FILE.tsv" in stderr, slug
        expected = directory / "batch.expected.tsv"
        expected.write_bytes(reordered)
        record = {"slug": slug, "version": project["version"], "commit": project["commit"],
                  "distribution": project["distribution"], "binarySha256": sha(exe.read_bytes()),
                  "normalOutputSha256": sha(original), "batchOutputSha256": sha(reordered),
                  "sampleRows": len(valid), "mixedRows": len(got)}
        return slug, (exe, vendor, expected, record)

    workers = min(3, os.cpu_count() or 1)
    with ThreadPoolExecutor(workers) as pool:
        builds = dict(pool.map(compile_one, projects))
    records = [result[3] for result in builds.values()]
    report = out / ("workflow-checks-" + target + ".json")
    report.write_text(json.dumps({"compiler": manifest["compiler"], "version": version, "target": target,
                                 "projects": records}, indent=2) + "\n", encoding="utf-8")
    if selected:
        print(f"Verified {len(records)} selected projects on {target}")
        return
    files = {n: root / n for n in ["manifest.json", "LICENSE-MIT", "LICENSE-APACHE"]}
    files["verification.json"] = report
    layouts = {"windows-x64": ".zip", "linux-x64": ".tar.gz", "macos-arm64": ".tar.gz"}
    if target not in layouts:
        raise ValueError(f"Unsupported target {target}")
    bundled_readme = temp / "README.md"
    bundled_readme.write_text(
        "# Blyx workflow commands\n\nThe bin directory contains 51 native executables. Run a command with no arguments "
        "for its example or use `--help` for positional arguments. To process a tab-separated file, use "
        "`bin/warbler --batch-file examples/warbler/window_sample.tsv` "
        "(Windows: `.\\bin\\warbler.exe --batch-file examples\\warbler\\window_sample.tsv`). "
        "Required column names are shown in each sample. Columns may appear in any order. "
        "Each line of output begins with the input line number. A malformed row yields exit status 1 after the remaining rows run. "
        "Missing files and invalid headers return 2. Each examples directory includes the expected output.\n",
        encoding="utf-8")
    files["README.md"] = bundled_readme
    for slug, (exe, vendor, expected, record) in builds.items():
        sample = {"window_sample.tsv": vendor / "window_sample.tsv", "batch_sample.tsv": vendor / "batch_sample.tsv",
                  "batch.expected.tsv": expected, "normal.expected.txt": vendor / "expected/command.txt"}
        if record["distribution"] == "bundle":
            files["bin/" + slug + suffix] = exe
            files.update({"examples/" + slug + "/" + n: p for n, p in sample.items()})
            continue
        readme = exe.parent / "README.md"
        command_name = slug + "-demo" + suffix
        readme.write_text(f"# {slug} workflow demo\n\nRun `./{command_name}` to reproduce the original example. "
                          f"Use `./{command_name} --batch-file examples/window_sample.tsv` to process a TSV with named columns. "
                          f"On Windows, use `.\\{command_name}` in PowerShell. Compare the results with "
                          "`examples/batch.expected.tsv`. Invalid rows are reported before the command exits with status 1. "
                          "Missing input and invalid headers return 2. Rebuild the executable with "
                          f"`blyxc build project.blyx -o demo-local{suffix}` from the extracted directory.\n", encoding="utf-8")
        # Keep the original archive layout, including package sources, fixtures and artwork.
        entries = {p.relative_to(vendor).as_posix(): p for p in vendor.rglob("*") if p.is_file()}
        entries.update({command_name: exe, "UPSTREAM.md": vendor / "README.md", "README.md": readme,
                        "project.blyx": vendor / "workflow_cli.blyx"})
        entries.update({"examples/" + n: p for n, p in sample.items()})
        name = f"blyx-{slug}-{version}-{target}"
        write_archive(out / (name + layouts[target]), {name + "/" + n: p for n, p in entries.items()})
    sumfile = temp / "SHA256SUMS"
    sumfile.write_text("".join(sha(path.read_bytes()) + "  " + name + "\n" for name, path in sorted(files.items())),
                       encoding="ascii")
    files["SHA256SUMS"] = sumfile
    write_archive(out / f"blyx-ecosystem-{version}-{target}.zip", files)
    print(f"Verified {len(builds)} native programs on {target}, including default transcripts, named TSV and error handling")
