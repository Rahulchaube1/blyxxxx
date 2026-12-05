"""Rebuild successive Direct releases or the primary language self-host in an offline chroot.

Run from the repository root on a Linux x86-64 host with Python 3:
  base=https://github.com/Rahulchaube1/blyxxxx/releases/download
  curl -fL "$base/direct-v0.5.0/blyxc-direct-linux-x86_64.tar.gz" -o previous.tar.gz
  curl -fL "$base/direct-v0.6.0/blyxc-direct-linux-x86_64.tar.gz" -o current.tar.gz
  sudo unshare --net python3 tools/verify-direct-empty-root.py previous.tar.gz current.tar.gz
"""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import platform
import socket
import subprocess
import tarfile
import tempfile


ARCHIVES = {
    "0.1.0": "e6feca9ad3f27542de9fc350553edb2a2e9d8ef431ca74264ac1ff32b8a5f9a1",
    "0.2.0": "4a89f10fdce9b3ce6f981fea9fe810b23e55a1f5264537ab82a25c39ad25567d",
    "0.3.0": "7c1e4cd3ea9fc759b7292105f47094b7d6ea3fa1d271224af09ab6339560f8a5",
    "0.4.0": "5a7eb602e8ebc905d396947978656d160a04869797d7fa9cafd54047ec67e069",
    "0.5.0": "43a9527477e586d44239ed3d7b682a7f9fa173c0612798b5b613d8f000147f34",
    "0.6.0": "b32125428e372ce74f492e852985789f3683bf40519dc0d33dd18c66d45bf618",
}
EXAMPLE = "examples/reading-labels/"
UNPRIVILEGED_ID = 65534


def digest(data):
    return hashlib.sha256(data).hexdigest()


def release_files(version, path, names):
    data = path.read_bytes()
    if digest(data) != ARCHIVES[version]:
        raise ValueError(f"{path} differs from the published {version} archive")
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as archive:
        files = {}
        for name in names:
            member = archive.getmember(name)
            if not member.isfile():
                raise ValueError(f"Expected a regular archive member for {name}")
            files[name] = archive.extractfile(member).read()
        return files


def inventory(root):
    return {
        "/" + path.relative_to(root).as_posix(): (
            {"bytes": path.stat().st_size, "sha256": digest(path.read_bytes())}
            if path.is_file() else {"type": "directory"}
        )
        for path in sorted(root.rglob("*"))
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("previous", type=Path)
    parser.add_argument("current", type=Path, help="current Direct archive or main-language compiler source directory")
    parser.add_argument("--main-language", choices=["0.5.0"], help="verify the primary language's source and bundled self-host")
    args = parser.parse_args()
    if platform.system() != "Linux" or platform.machine() != "x86_64" or os.geteuid() != 0:
        parser.error("Use root on Linux x86-64 to create the temporary chroot")
    interfaces = sorted(name for _, name in socket.if_nameindex())
    if interfaces != ["lo"]:
        parser.error("Run with unshare --net for an isolated network namespace")

    by_digest = {checksum: version for version, checksum in ARCHIVES.items()}
    previous_version = by_digest.get(digest(args.previous.read_bytes()))
    releases = list(ARCHIVES)
    if args.main_language:
        if previous_version != "0.6.0":
            parser.error("The main 0.5.0 language release uses the archived Direct 0.6.0 seed")
        current_version = previous_version
    else:
        current_version = by_digest.get(digest(args.current.read_bytes()))
        if (previous_version, current_version) not in zip(releases, releases[1:]):
            parser.error("Expected checksum-verified archives for two consecutive published releases")
    previous = release_files(previous_version, args.previous, ["blyxc"])
    names = ["blyxc", "compiler.blyx", EXAMPLE + "main.blyx", EXAMPLE + "labels.blyx"]
    samples = [
        ("0.3.0", "packed-reading", "packed", b"ready: true\nchannel: 10\nreading: 300\nready after toggle: false\n"),
        ("0.4.0", "status-policy", "policy", b"accept\nretry\ninvestigate\nretry budget exhausted\n"),
        ("0.6.0", "branch-count", "branch-count", b"3\n3\n2\n"),
        ("0.5.0", "range-windows", "range-windows", b"0\n4\n8\n12\n9223372036854775807\n"),
    ]
    available = [(name, binary, stdout) for first, name, binary, stdout in samples
                 if releases.index(first) <= releases.index(current_version)]
    names.extend(f"examples/{name}.blyx" for name, _, _ in available)
    if args.main_language:
        repo = Path(__file__).resolve().parents[1]
        evidence = repo / "tools/benchmarks/native-language-050"
        receipt = json.loads((evidence / "linux-x86_64.json").read_bytes())
        current = {"blyxc": (args.current / "prebuilt/linux-x86_64.bin").read_bytes(),
                   "compiler.blyx": (args.current / "compiler.blyx").read_bytes()}
        if digest(current["blyxc"]) != receipt["compiler_sha256"] or digest(current["compiler.blyx"]) != receipt["source_sha256"]:
            parser.error("Compiler or source differs from the primary language release receipt")
        for name in names[2:]:
            current[name] = (repo / "examples/direct" / name.removeprefix("examples/")).read_bytes()
        current["examples/native-values.blyx"] = (evidence / "native-values.blyx").read_bytes()
        available.append(("native-values", "native-values", b"0.00000000000000000001\n-1\n20\ntrue\n"))
    else:
        current = release_files(current_version, args.current, names)
    report = {"host_kernel": platform.release(), "architecture": platform.machine(),
              "uid": UNPRIVILEGED_ID, "gid": UNPRIVILEGED_ID, "path": "",
              "network_interfaces": interfaces, "archive_sha256": {
                  previous_version: ARCHIVES[previous_version], current_version: ARCHIVES[current_version]
              }, "commands": []}
    if args.main_language:
        report["main_language_release"] = args.main_language
    with tempfile.TemporaryDirectory(prefix="blyx-empty-root-") as tmp:
        root = Path(tmp)
        root.chmod(0o555)
        scratch = root / "scratch"
        scratch.mkdir(mode=0o700)
        os.chown(scratch, UNPRIVILEGED_ID, UNPRIVILEGED_ID)
        seed = root / "seed"
        seed.write_bytes(previous["blyxc"])
        seed.chmod(0o555)
        source = root / "compiler.blyx"
        source.write_bytes(current["compiler.blyx"])
        source.chmod(0o444)

        def enter():
            os.chroot(root)
            os.chdir("/")
            os.setgroups([])
            os.setresgid(UNPRIVILEGED_ID, UNPRIVILEGED_ID, UNPRIVILEGED_ID)
            os.setresuid(UNPRIVILEGED_ID, UNPRIVILEGED_ID, UNPRIVILEGED_ID)
            os.umask(0o077)

        def run(*argv, expected=b""):
            result = subprocess.run(argv, preexec_fn=enter, close_fds=True, env={"PATH": ""},
                                    input=b"", capture_output=True, timeout=60)
            if (result.returncode, result.stdout, result.stderr) != (0, expected, b""):
                raise RuntimeError(f"{argv}: exit={result.returncode}, stdout={result.stdout!r}, stderr={result.stderr!r}")
            report["commands"].append({"argv": argv, "exit": result.returncode, "stdout": result.stdout.decode()})

        report["initial_inventory"] = inventory(root)
        run("/seed", "--version", expected=f"blyxc direct {previous_version}\n".encode())
        compiler = "/seed"
        for generation in ["stage1", "stage2", "stage3"]:
            target = "/scratch/" + generation
            run(compiler, "build", "/compiler.blyx", "-o", target)
            compiler = target
        released = current["blyxc"]
        for name in ["stage2", "stage3"]:
            if (scratch / name).read_bytes() != released:
                raise ValueError(f"{name} differs from the released binary")
        report["published_compiler_sha256"] = digest(released)
        run(compiler, "--version", expected=f"blyxc direct {current_version}\n".encode())
        report["inventory_after_self_build"] = inventory(root)

        for name in ["main.blyx", "labels.blyx"]:
            path = scratch / name
            path.write_bytes(current[EXAMPLE + name])
            path.chmod(0o444)
        sources = ["/scratch/main.blyx", "/scratch/labels.blyx"]
        run(compiler, "check", *sources)
        run(compiler, "build", *sources, "-o", "/scratch/reading-labels")
        run("/scratch/reading-labels", expected=b"Log the reading\nReview the change\n")
        for name, binary, expected in available:
            source = scratch / (name + ".blyx")
            source.write_bytes(current["examples/" + source.name])
            source.chmod(0o444)
            run(compiler, "build", "/scratch/" + source.name, "-o", "/scratch/" + binary)
            run("/scratch/" + binary, expected=expected)
        report["final_inventory"] = inventory(root)
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
