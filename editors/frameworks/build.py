"""Build the individual framework editors from the catalog's pinned inputs."""

import argparse
import hashlib
import io
import json
import os
import shutil
import subprocess
import tempfile
import zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path, PurePosixPath
from urllib.request import Request, urlopen
from xml.etree import ElementTree


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
NEST = "https://nest.blyx-lang.space/"


def encoded(value):
    return (json.dumps(value, indent=2, ensure_ascii=False) + "\n").encode()


def sha(data):
    return hashlib.sha256(data).hexdigest()


def get(url):
    with urlopen(Request(url, headers={"User-Agent": "Blyx-framework-editor-builder"}), timeout=60) as response:
        return response.read()


def zip_files(data, prefix=""):
    files = {}
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        for member in archive.infolist():
            if member.is_dir() or not member.filename.startswith(prefix):
                continue
            name = member.filename[len(prefix):]
            parts = PurePosixPath(name).parts
            if not parts or ".." in parts or ":" in name or "\\" in name or name.startswith("/") or name in files:
                raise ValueError(f"Invalid or duplicate archive member {name!r}")
            files[name] = archive.read(member)
    return files


def tree_hash(files):
    computed = hashlib.sha256()
    for name, value in sorted(files.items()):
        computed.update(name.encode() + b"\0" + hashlib.sha256(value).digest())
    return computed.hexdigest()


def prior_files(row, cache):
    prior = row.get("previous")
    if not prior:
        return {}
    if "file" in prior:
        data = (ROOT / prior["file"]).read_bytes()
    else:
        cached = cache / (prior["sha256"] + ".vsix")
        data = cached.read_bytes() if cached.is_file() else get(prior["url"])
        if sha(data) == prior["sha256"] and not cached.exists():
            cached.write_bytes(data)
    if sha(data) != prior["sha256"]:
        raise ValueError(f"Previous editor checksum mismatch for {row['slug']}")
    files = zip_files(data, "extension/")
    package = json.loads(files["package.json"])
    if (package["name"], package["publisher"], package["version"]) != (row["name"], "RahulChaube", prior["version"]):
        raise ValueError(f"Previous editor identity mismatch for {row['slug']}")
    return files


def package_sources(row, directory):
    slug, version = row["slug"], row["version"]
    published = row.get("nestSourceTreeSha256", row["sourceTreeSha256"])
    if directory:
        folder = directory / slug
        if not folder.is_dir():
            raise ValueError(f"Missing installed package in {folder}")
        files = {p.relative_to(folder).as_posix(): p.read_bytes() for p in folder.rglob("*") if p.is_file()}
        expected = {published, row["sourceTreeSha256"]}
    else:
        records = json.loads(get(NEST + f"api/v1/packages/{slug}.json"))["versions"]
        release, = [v for v in records if v["version"] == version and v["slug"] == slug]
        data = get(NEST + release["archive"].lstrip("/"))
        if sha(data) != release["sha256"]:
            raise ValueError(f"Registry checksum mismatch for {slug}")
        files = zip_files(data)
        expected = {published}
    # The public Nest archive can include editor packaging and later project artwork.
    # Both complete trees are pinned; a change to any file still fails validation.
    if tree_hash(files) not in expected:
        raise ValueError(f"Installed package differs from the release catalog: {slug}@{version}")
    prefix = f"vendor/{slug}/"
    if not all(prefix+x in files for x in ("verify_install.blyx", "verification.blyx", row["module"] + ".blyx",
                                            "batch_example.blyx", "batch_example.expected.txt",
                                            "window_example.blyx", "window_example.expected.txt",
                                            "batch_tests.blyx", "window_tests.blyx")):
        raise ValueError(f"Incomplete package: {slug}")
    if "main.blyx" not in files or "expected.txt" not in files:
        raise ValueError(f"Missing runnable project or expected output for {slug}")
    return files


def check_tasks(row):
    slug, display = row["slug"], row["title"]
    extension = "${extensionInstallFolder:RahulChaube." + row["name"] + "}"
    workspace = "${workspaceFolder}"
    entries = [
        (f"Blyx: Verify bundled {display}", f"{extension}/starter/vendor/{slug}/verify_install.blyx"),
        (f"Blyx: Verify installed {display} (vendor)", f"{workspace}/vendor/{slug}/verify_install.blyx"),
        (f"Blyx: Verify installed {display} (src/vendor)", f"{workspace}/src/vendor/{slug}/verify_install.blyx"),
        (f"Blyx: Run bundled {display} batch example", f"{extension}/starter/vendor/{slug}/batch_example.blyx"),
        (f"Blyx: Run bundled {display} window example", f"{extension}/starter/vendor/{slug}/window_example.blyx"),
    ]
    tasks = [{"label": label, "type": "process", "command": "blyxc", "args": ["native-run", source],
              "options": {"cwd": workspace}, "problemMatcher": []} for label, source in entries]
    # Test the developer's editable project, including local changes to its vendor directory.
    labels = []
    for suite in ("batch", "window"):
        label = f"Blyx: Test {display} {suite} behavior"
        labels.append(label)
        tasks.append({"label": label, "type": "process", "command": "blyxc",
                      "args": ["native-run", f"{workspace}/vendor/{slug}/{suite}_tests.blyx"],
                      "options": {"cwd": workspace}, "problemMatcher": []})
    tasks.append({"label": f"Blyx: Test {display} project", "group": "test",
                  "dependsOrder": "sequence", "dependsOn": labels, "problemMatcher": []})
    return {"version": "2.0.0", "tasks": tasks}


def snippet_lines(value):
    # VS Code's snippet grammar treats $, }, and backslash specially.
    return [line.replace("\\", "\\\\").replace("$", "\\$").replace("}", "\\}") for line in value.splitlines()]


def task_snippets(row, tasks):
    name = row["title"]
    prefix = row["name"] + "-verify"
    return {
        f"Verify {name} (workspace tasks)": {
            "prefix": prefix + "-tasks", "description": f"Create a tasks file for {name} checks",
            "isFileTemplate": True, "body": snippet_lines(json.dumps(tasks, indent=2)),
        },
        f"Verify bundled {name} (one task)": {
            "prefix": prefix + "-task", "description": f"Insert one {name} task into an existing tasks array",
            "body": snippet_lines(json.dumps(tasks["tasks"][0], indent=2)),
        },
        f"Run bundled {name} batch example (one task)": {
            "prefix": prefix + "-batch", "description": f"Insert a process task for the {name} batch example",
            "body": snippet_lines(json.dumps(tasks["tasks"][3], indent=2)),
        },
        f"Run bundled {name} window example (one task)": {
            "prefix": prefix + "-window", "description": f"Insert a process task for the {name} window example",
            "body": snippet_lines(json.dumps(tasks["tasks"][4], indent=2)),
        },
    }


def readme(row):
    name, slug, version = row["title"], row["slug"], row["version"]
    return f"""## Test your {name} project

Copy the bundled `starter` directory to a writable folder and open it in VS Code. Choose **Tasks: Run Test Task → Blyx: Test {name} project**. The task runs the batch and window regression suites against your local framework source. A failed assertion stops the task and returns a nonzero exit code. Install the general Blyx CLI to run these native tests. [Blyx CLI downloads](https://www.blyx-lang.space/download)

## Run {name} {version} examples

In a trusted workspace, choose **Blyx: Run Installed Framework Example** with Blyx Language 1.6.0 or later. Select **{name}**, then the starter, batch or window example. The general Blyx CLI executes a temporary copy and compares stdout with the shipped expected output. A mismatch identifies the first differing line and column. [Language editor](https://github.com/Rahulchaube1/blyxxxx/releases/tag/editor-v1.6.0)

To run the window example as a workspace task, insert **Run bundled {name} window example (one task)**. Its source and reference output are `vendor/{slug}/window_example.blyx` and `window_example.expected.txt`. The batch task also remains available.

## Check {name} in VS Code

This editor includes the exact Blyx framework source and its installation checks. Open a trusted desktop workspace with the general Blyx CLI, its native toolchain and a host linker available. The command below uses the general CLI's `native-run` command. [CLI installation](https://www.blyx-lang.space/download)

1. Create an empty `.vscode/tasks.json`. Choose **Snippets: Fill File with Snippet** and select **Verify {name} (workspace tasks)**. If you have a tasks array already, insert the **Verify bundled {name} (one task)** snippet there.
2. Choose **Tasks: Run Task → Blyx: Verify bundled {name}**. On success the terminal prints `{slug}: installation checks passed`. On failure the command reports the failed check and exits with code 1.
3. To check a project copy, run `nest add {slug}@{version}` and choose the installed-package task matching your project's `vendor` or `src/vendor` directory.

The extension's `starter` directory is also a complete project. Copy it to a writable folder, open that folder in VS Code, and choose **Tasks: Run Task → Blyx: Run supplied example**. Compare the terminal output with `expected.txt`.

```sh
blyxc native-run vendor/{slug}/verify_install.blyx
```

In a Blyx test, import `vendor::{slug}::verification` and call `{slug}_verify_install()`. The result is zero on success or the number of the first failed check. [Package and source files](https://nest.blyx-lang.space/packages/{slug}.html)
"""


def assemble(row, cache, directory):
    files = prior_files(row, cache)
    source = package_sources(row, directory)
    package = json.loads(files.get("package.json", b"{}"))
    if not package:
        package.update(name=row["name"], publisher="RahulChaube", displayName="Blyx " + row["title"],
                       description=row["description"], license=row["license"], icon="icon.png",
                       categories=["Snippets", "Programming Languages"], engines={"vscode": "^1.93.0"},
                       repository={"type": "git", "url": row["repository"] + ".git"},
                       homepage=f"{NEST}packages/{row['slug']}.html")
        files["icon.png"] = (ROOT / row["icon"]).read_bytes()
        files["LICENSE.txt"] = (ROOT / "LICENSE-MIT").read_bytes()
        if "Apache" in row["license"]:
            files["LICENSE-APACHE"] = (ROOT / "LICENSE-APACHE").read_bytes()
    package["version"] = row["version"]
    language_id = "RahulChaube.blyx-language"
    dependencies = package.setdefault("extensionDependencies", [])
    if language_id.casefold() not in {dep.casefold() for dep in dependencies}:
        dependencies.append(language_id)
    package["repository"] = {"type": "git", "url": row["repository"] + ".git"}
    package["blyxFramework"] = {"slug": row["slug"], "examples": ["starter", "batch", "window"]}
    contributions = package.setdefault("contributes", {})
    contributions.setdefault("snippets", []).append({"language": "jsonc", "path": "./checks/tasks-snippets.json"})
    tasks = check_tasks(row)
    files["checks/tasks.json"] = encoded(tasks)
    files["checks/tasks-snippets.json"] = encoded(task_snippets(row, tasks))
    provenance = {key: row[key] for key in ("slug", "module", "version")}
    provenance["sourceTreeSha256"] = tree_hash(source)
    files["checks/package.json"] = encoded(provenance)
    # Replace the older starter package as a unit; a removed module must not survive an upgrade.
    files = {name: val for name, val in files.items()
             if not name.startswith(f"starter/vendor/{row['slug']}/")}
    files.update(("starter/" + name, val) for name, val in source.items())
    task_path = "starter/.vscode/tasks.json"
    starter_tasks = json.loads(files.get(task_path, b'{"version":"2.0.0","tasks":[]}'))
    starter_tasks["tasks"].append({"label": "Blyx: Run supplied example", "type": "process", "command": "blyxc",
                                  "args": ["native-run", "${workspaceFolder}/main.blyx"],
                                  "options": {"cwd": "${workspaceFolder}"}, "problemMatcher": []})
    starter_tasks["tasks"].extend(tasks["tasks"])
    files[task_path] = encoded(starter_tasks)
    if "files" in package:
        package["files"] = [*package["files"], "checks/**", "starter/**", "starter/.vscode/tasks.json"]
    files["package.json"] = encoded(package)
    name = next((n for n in files if n.lower() == "readme.md"), "README.md")
    previous = files.get(name, ("# " + package["displayName"] + "\n").encode()).decode("utf-8-sig")
    heading, _, remainder = previous.partition("\n")
    files[name] = (heading + "\n\n" + readme(row) + "\n" + remainder.lstrip()).encode()
    return files, source


def build(row, args):
    filename = f"{row['name']}-{row['version']}.vsix"
    with tempfile.TemporaryDirectory(dir=args.output) as stage_name:
        stage = Path(stage_name)
        target = stage / filename
        if row.get("canonical"):
            source = package_sources(row, args.packages)
            canonical = row["canonical"]
            binary = get(canonical["url"])
            if sha(binary) != canonical["sha256"]:
                raise ValueError(f"Incorrect upstream native editor digest for {filename}")
            target.write_bytes(binary)
        else:
            files, source = assemble(row, args.cache, args.packages)
            raw = stage / "input"
            raw.mkdir()
            for relative, data in files.items():
                member = raw / relative
                member.parent.mkdir(exist_ok=True, parents=True)
                member.write_bytes(data)
            result = subprocess.run([args.vsce, "package", "--no-dependencies", "--allow-missing-repository",
                                     "--out", str(target)], cwd=raw, capture_output=True)
            if result.returncode:
                raise RuntimeError(f"{row['slug']}: {(result.stdout + result.stderr).decode(errors='replace')[-2000:]}")
        with zipfile.ZipFile(target) as bundle:
            if bundle.testzip():
                raise ValueError(f"Failed ZIP integrity in {filename}")
            identity = ElementTree.fromstring(bundle.read("extension.vsixmanifest")).find(".//{*}Identity")
            for key, value in {"Id": row["name"], "Publisher": "RahulChaube", "Version": row["version"]}.items():
                if identity is None or identity.get(key) != value:
                    raise ValueError(f"Wrong {key} for {filename}")
            for name, data in source.items():
                if bundle.read("extension/starter/" + name) != data:
                    raise ValueError(f"Missing or changed installed file {name} in {filename}")
            manifest = json.loads(bundle.read("extension/package.json"))
            for cont in manifest["contributes"]["snippets"]:
                json.loads(bundle.read("extension/" + cont["path"].removeprefix("./")))
            if not bundle.read("extension/" + manifest["icon"]).startswith(b"\x89PNG"):
                raise ValueError(f"Missing framework artwork in {filename}")
        dest = args.output / filename
        os.replace(target, dest)
        return row["slug"], sha(dest.read_bytes()), filename


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--catalog", type=Path, default=HERE/"catalog.json")
    parser.add_argument("--packages", type=Path, help="local installed package roots under <slug>/vendor/<slug>")
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--cache", type=Path, required=True)
    parser.add_argument("--vsce", default=shutil.which("vsce.cmd" if os.name == "nt" else "vsce"))
    parser.add_argument("--jobs", type=int, default=2)
    parser.add_argument("slugs", nargs="*")
    args = parser.parse_args()
    if not args.vsce or not (1 <= args.jobs <= 8):
        parser.error("supply @vscode/vsce and 1 to 8 parallel jobs")
    args.output = args.output.resolve()
    args.cache = args.cache.resolve()
    for folder in (args.output, args.cache):
        folder.mkdir(exist_ok=True, parents=True)
    catalog = json.loads(args.catalog.read_bytes())
    entries = {r["slug"]: r for r in catalog}
    if len(entries) != len(catalog) or len({r["name"] for r in catalog}) != len(catalog):
        raise ValueError("Duplicate package or editor identifier")
    rows = [entries[s] for s in args.slugs] if args.slugs else catalog
    with ThreadPoolExecutor(args.jobs) as pool:
        for slug, digest, name in pool.map(lambda row: build(row, args), rows):
            print(f"{digest}  {name}", flush=True)


if __name__ == "__main__":
    main()
