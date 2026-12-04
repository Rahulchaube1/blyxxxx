"""Build one platform-specific VSIX from its checksummed Blyx Direct release archive."""

import argparse
import hashlib
import json
import os
import shutil
import stat
import subprocess
import tarfile
import tempfile
import zipfile
from pathlib import Path
from xml.etree import ElementTree


ROOT = Path(__file__).resolve().parents[1]
EDITOR = ROOT / "editors" / "direct"
PLATFORMS = {
    "blyxc-direct-windows-x86_64.zip": ("win32-x64", "blyxc.exe"),
    "blyxc-direct-linux-x86_64.tar.gz": ("linux-x64", "blyxc"),
}


def verify_checksum(archive, manifest):
    matches = []
    for line in manifest.read_text(encoding="utf-8").splitlines():
        fields = line.split(maxsplit=1)
        if len(fields) == 2 and fields[1].lstrip("*") == archive.name:
            matches.append(fields[0].lower())
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    if matches != [digest]:
        raise ValueError(f"Missing, duplicate, or incorrect checksum for {archive.name}")


def read_members(archive, names):
    if archive.suffix == ".zip":
        with zipfile.ZipFile(archive) as source:
            for name in names:
                if source.namelist().count(name) != 1:
                    raise ValueError(f"Expected one copy of {name} in {archive.name}")
            return {name: source.read(name) for name in names}
    with tarfile.open(archive, "r:gz") as source:
        files = {}
        for member in source:
            if member.name not in names:
                continue
            if not member.isfile() or member.name in files:
                raise ValueError(f"Invalid release member {member.name}")
            files[member.name] = source.extractfile(member).read()
        if set(files) != set(names):
            raise ValueError(f"Missing release members: {set(names) - set(files)}")
        return files


def write_file(stage, name, data):
    path = stage / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)


def prepare(stage, archive, executable, version):
    files = read_members(archive, [
        executable, "compiler.blyx", "LICENSE-MIT", "LICENSE-APACHE",
        "examples/annotated_readings.blyx", "examples/packed-reading.blyx", "examples/status-policy.blyx",
        "examples/range-windows.blyx", "examples/branch-count.blyx",
    ])
    version_string = f"blyxc direct {version}".encode()
    if version_string + b'"' not in files["compiler.blyx"] or version_string not in files[executable]:
        raise ValueError("Compiler release version differs from editor version")
    for name in ("package.json", "README.md", "CHANGELOG.md", "walkthrough.md", "tasks.json"):
        shutil.copyfile(EDITOR / name, stage / name)
    shutil.copyfile(ROOT / "editors/code/blyx.png", stage / "blyx.png")
    shutil.copyfile(ROOT / "editors/code/LICENSE", stage / "LICENSE")
    for name in ("compiler.blyx", "LICENSE-MIT", "LICENSE-APACHE"):
        write_file(stage, f"compiler/{name}", files[name])
    write_file(stage, f"bin/{executable}", files[executable])
    (stage / "bin" / executable).chmod(0o755)
    write_file(stage, "starter/reading.blyx", files["examples/annotated_readings.blyx"])
    write_file(stage, "starter/packed-reading.blyx", files["examples/packed-reading.blyx"])
    write_file(stage, "starter/status-policy.blyx", files["examples/status-policy.blyx"])
    write_file(stage, "starter/range-windows.blyx", files["examples/range-windows.blyx"])
    write_file(stage, "starter/branch-count.blyx", files["examples/branch-count.blyx"])
    tasks = (stage / "tasks.json").read_text(encoding="utf-8")
    write_file(stage, "starter/.vscode/tasks.json", tasks.encode())
    snippet = {
        "Blyx Direct workspace tasks": {
            "prefix": "blyx-direct-tasks",
            "description": "Set up native Blyx checks, builds and execution",
            "isFileTemplate": True,
            "body": [line.replace("$", r"\$") for line in tasks.splitlines()],
        },
    }
    write_file(stage, "snippets/tasks.json", (json.dumps(snippet, indent=2) + "\n").encode())
    return files[executable]


def ensure_executable_mode(vsix, scratch, binary_path):
    # The Windows filesystem cannot convey Unix executable permissions to vsce.
    with zipfile.ZipFile(vsix) as source:
        member = source.getinfo(binary_path)
        if member.create_system == 3 and (member.external_attr >> 16) & 0o111 == 0o111:
            return
        with zipfile.ZipFile(scratch, "w") as output:
            for entry in source.infolist():
                data = source.read(entry)
                if entry.filename == binary_path:
                    entry.create_system = 3
                    entry.external_attr = (stat.S_IFREG | 0o755) << 16
                output.writestr(entry, data)
    os.replace(scratch, vsix)


def validate(vsix, target, executable, binary, version):
    with zipfile.ZipFile(vsix) as package:
        identity = ElementTree.fromstring(package.read("extension.vsixmanifest")).find(".//{*}Identity")
        metadata = {"Id": "blyx-direct", "Publisher": "RahulChaube", "Version": version, "TargetPlatform": target}
        if identity is None or any(identity.get(key) != value for key, value in metadata.items()):
            raise ValueError("Incorrect VSIX identity or target platform")
        if package.read(f"extension/bin/{executable}") != binary:
            raise ValueError("Packaged compiler does not match the verified release archive")
        if not package.read("extension/LICENSE.txt"):
            raise ValueError("Missing editor license")
        if package.read("extension/tasks.json") != package.read("extension/starter/.vscode/tasks.json"):
            raise ValueError("Starter task file differs from the workspace template")
        if any(name.lower().endswith((".js", ".ts", ".rs", ".wasm")) for name in package.namelist()):
            raise ValueError("Unexpected program in declarative native extension")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path, help="official Direct .zip or .tar.gz release asset")
    parser.add_argument("checksums", type=Path, help="the release's SHA256SUMS")
    parser.add_argument("output", type=Path, help="directory for the VSIX")
    parser.add_argument("--vsce", default=shutil.which("vsce.cmd" if os.name == "nt" else "vsce"))
    args = parser.parse_args()
    if args.archive.name not in PLATFORMS or not args.vsce:
        parser.error("supply a named release archive and install @vscode/vsce")
    verify_checksum(args.archive, args.checksums)
    target, executable = PLATFORMS[args.archive.name]
    version = json.loads((EDITOR / "package.json").read_text(encoding="utf-8"))["version"]
    args.output.mkdir(parents=True, exist_ok=True)
    result = args.output.resolve() / f"blyx-direct-{version}-{target}.vsix"
    with tempfile.TemporaryDirectory(dir=result.parent) as temp:
        work = Path(temp)
        stage = work / "extension"
        stage.mkdir()
        binary = prepare(stage, args.archive, executable, version)
        packaged = work / "extension.vsix"
        subprocess.run([args.vsce, "package", "--target", target, "--no-dependencies",
                        "--out", str(packaged)], cwd=stage, check=True)
        if target == "linux-x64":
            ensure_executable_mode(packaged, work / "unix.vsix", f"extension/bin/{executable}")
        validate(packaged, target, executable, binary, version)
        os.replace(packaged, result)
    print(f"{hashlib.sha256(result.read_bytes()).hexdigest()}  {result.name}")


if __name__ == "__main__":
    main()
