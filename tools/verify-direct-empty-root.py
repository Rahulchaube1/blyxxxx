"""Rebuild the published Linux Direct 0.2.0 from 0.1.0 in an empty, offline chroot.

Run from the repository root on a Linux x86-64 host with Python 3:
  base=https://github.com/Rahulchaube1/blyxxxx/releases/download
  curl -fL "$base/direct-v0.1.0/blyxc-direct-linux-x86_64.tar.gz" -o previous.tar.gz
  curl -fL "$base/direct-v0.2.0/blyxc-direct-linux-x86_64.tar.gz" -o current.tar.gz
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
    parser.add_argument("current", type=Path)
    args = parser.parse_args()
    if platform.system() != "Linux" or platform.machine() != "x86_64" or os.geteuid() != 0:
        parser.error("Use root on Linux x86-64 to create the temporary chroot")
    interfaces = sorted(name for _, name in socket.if_nameindex())
    if interfaces != ["lo"]:
        parser.error("Run with unshare --net for an isolated network namespace")

    previous = release_files("0.1.0", args.previous, ["blyxc"])
    current = release_files("0.2.0", args.current,
                            ["blyxc", "compiler.blyx", EXAMPLE + "main.blyx", EXAMPLE + "labels.blyx"])
    report = {"host_kernel": platform.release(), "architecture": platform.machine(),
              "uid": UNPRIVILEGED_ID, "gid": UNPRIVILEGED_ID, "path": "",
              "network_interfaces": interfaces, "archive_sha256": ARCHIVES, "commands": []}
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
        run("/seed", "--version", expected=b"blyxc direct 0.1.0\n")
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
        run(compiler, "--version", expected=b"blyxc direct 0.2.0\n")
        report["inventory_after_self_build"] = inventory(root)

        for name in ["main.blyx", "labels.blyx"]:
            path = scratch / name
            path.write_bytes(current[EXAMPLE + name])
            path.chmod(0o444)
        sources = ["/scratch/main.blyx", "/scratch/labels.blyx"]
        run(compiler, "check", *sources)
        run(compiler, "build", *sources, "-o", "/scratch/reading-labels")
        run("/scratch/reading-labels", expected=b"Log the reading\nReview the change\n")
        report["final_inventory"] = inventory(root)
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
