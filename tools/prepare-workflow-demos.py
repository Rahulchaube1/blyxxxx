"""Assemble the workflow CLI source distribution from checksum-pinned Blyx releases."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import io
import json
from pathlib import Path, PurePosixPath
import re
from urllib.request import Request, urlopen
import zipfile


def digest(data):
    return hashlib.sha256(data).hexdigest()


def checked(url, sha, cache):
    cache.mkdir(parents=True, exist_ok=True)
    path = cache / sha
    if path.exists():
        data = path.read_bytes()
    else:
        with urlopen(Request(url, headers={"User-Agent": "Blyx-workflow-source"}), timeout=90) as response:
            data = response.read()
    if digest(data) != sha:
        raise ValueError(f"Checksum mismatch for {url}")
    if not path.exists():
        path.write_bytes(data)
    return data


def source_files(blob):
    files = {}
    with zipfile.ZipFile(io.BytesIO(blob)) as archive:
        for item in archive.infolist():
            if item.is_dir():
                continue
            name = PurePosixPath(item.filename)
            if name.is_absolute() or ".." in name.parts or "\\" in item.filename or ":" in item.filename:
                raise ValueError(f"Unexpected member {name}")
            if name.as_posix() in files:
                raise ValueError(f"Repeated member {name}")
            files[name.as_posix()] = archive.read(item)
    return files


def entrypoint(project, slug):
    # Leave the complete original command body intact. Ordinary arguments reach it unchanged.
    text = project.decode("utf-8")
    expression = r"(?m)^fn main\s*\(\s*\)\s*\{"
    legacy, replacements = re.subn(expression, "fn original_workflow_command() {", text)
    if replacements != 1:
        raise ValueError(f"{slug} has no unambiguous application entry point")
    imports = "use batch_file;\n"
    if "use std::cli;" not in text:
        imports += "use std::cli;\n"
    dispatch = Path(__file__).with_name("workflow-demo-entry.blyx").read_text(encoding="utf-8")
    dispatch = dispatch.replace("Usage: workflow ", "Usage: " + slug + " ")
    dispatch = dispatch.replace("workflow_batch_file(", slug + "_batch_file(")
    return (imports + legacy.rstrip() + "\n\n" + dispatch).encode()


def prepare(lock, cache, output):
    baseline = lock["baseline"]
    old = source_files(checked(baseline["url"], baseline["sha256"], cache))
    previous = json.loads(old["manifest.json"])
    libraries = [p for p in previous["packages"] if p["kind"] == "library"]
    expected = {p["slug"] for p in previous["packages"] if p["kind"] == "framework"}
    bundled = {p["slug"] for p in lock["projects"] if p["distribution"] == "bundle"}
    if expected != bundled:
        raise ValueError("Framework inventory differs from the preceding distribution")
    retained = {p["slug"] for p in libraries}
    files = {name: data for name, data in old.items()
             if name.startswith("vendor/") and name.split("/")[1] in retained}
    for name in ("LICENSE-MIT", "LICENSE-APACHE", "example.blyx"):
        files[name] = old[name]

    def get_project(p):
        slug = p["slug"]
        prefix = "vendor/" + slug + "/"
        package = source_files(checked(p["archive"], p["sha256"], cache))
        current = {}
        for name, content in package.items():
            if not name.startswith(prefix):
                continue
            local = name.removeprefix(prefix)
            if "/" not in local or local.startswith(("expected/", "assets/", "fixtures/")):
                current[name] = content
        # The previous bundle's project commands also specify their historical help and positional arguments.
        if slug in bundled:
            legacy = old[prefix + "project.blyx"]
            transcript = old[prefix + "expected/example.txt"]
        else:
            prev = p["previousDemo"]
            base = p["repository"].replace("https://github.com/", "https://raw.githubusercontent.com/") + "/" + prev["tag"] + "/"
            legacy = checked(base + "project.blyx", prev["sha256"]["project.blyx"], cache)
            transcript = checked(base + "expected/project.txt", prev["sha256"]["expected/project.txt"], cache)
        current[prefix + "previous-project.blyx"] = legacy
        current[prefix + "workflow_cli.blyx"] = entrypoint(legacy, slug)
        current[prefix + "expected/command.txt"] = transcript
        for fixture in ["batch_file.blyx", "window.blyx", "batch_sample.tsv", "window_sample.tsv", "LICENSE-MIT", "LICENSE-APACHE"]:
            if prefix + fixture not in current:
                raise ValueError(f"Missing {slug}/{fixture}")
        return current

    with ThreadPoolExecutor(5) as pool:
        for project in pool.map(get_project, lock["projects"]):
            files.update(project)
    manifest = {**lock, "format": "blyx-workflow-demos-2", "libraries": libraries}
    files["manifest.json"] = (json.dumps(manifest, indent=2) + "\n").encode()
    files["README.md"] = (
        "# Blyx workflow projects\n\n"
        "Each vendor directory contains the released Blyx modules, sample inputs and tests. "
        "`workflow_cli.blyx` keeps the project's original command and adds `--batch-file FILE.tsv`. "
        "The batch command maps columns by name and prints one numbered result per input row. "
        "The manifest records source versions, upstream checksums and the 102 library snapshots preserved from the first bundle.\n\n"
        "For example, change into `vendor/warbler`, run `blyxc build workflow_cli.blyx -o warbler`, "
        "then run `./warbler --batch-file window_sample.tsv`. On Windows use `-o warbler.exe` and `.\\warbler.exe`. "
        "These projects use the numerical Blyx toolchain. This distribution was built with blyxc "
        + lock["compiler"] + ".\n").encode()
    output.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(output, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as archive:
        for name, content in sorted(files.items()):
            entry = zipfile.ZipInfo(name, date_time=(1980, 1, 1, 0, 0, 0))
            entry.compress_type = zipfile.ZIP_DEFLATED
            entry.create_system = 3
            entry.external_attr = 0o100644 << 16
            archive.writestr(entry, content)
    print(f"{len(lock['projects'])} native workflow sources, {len(libraries)} retained source libraries, {digest(output.read_bytes())}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("lock", type=Path)
    parser.add_argument("--cache", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    prepare(json.loads(args.lock.read_bytes()), args.cache, args.out)
