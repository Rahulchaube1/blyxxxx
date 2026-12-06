"""Validate cross builds, exact cache hits, dirty sources, output integrity and linking."""
import argparse
import concurrent.futures
import os
import platform
import subprocess
import tempfile
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("compiler", type=Path)
parser.add_argument("--wsl", action="store_true", help="execute cross-compiled Linux programs using WSL on Windows")
args = parser.parse_args()
CLI = args.compiler.resolve()
SUFFIX = ".exe" if os.name == "nt" else ""
LINUX = "x86_64-unknown-linux-gnu"


def run(command, *, cwd=None, clean=False, success=True):
    env = os.environ.copy()
    if clean:
        env["PATH"] = ""
    result = subprocess.run([str(x) for x in command], capture_output=True, cwd=cwd, env=env, timeout=120)
    if (result.returncode == 0) != success:
        raise AssertionError(f"{command!s}: {result.returncode}\n{result.stdout!r}\n{result.stderr!r}")
    return result


def execute_linux(path):
    if platform.system() == "Linux" and platform.machine() in ("x86_64", "amd64"):
        return run([path]).stdout
    if args.wsl:
        unix_path = run(["wsl.exe", "-d", "Ubuntu", "--exec", "wslpath", "-u", str(path)]).stdout.decode().rstrip()
        return run(["wsl.exe", "-d", "Ubuntu", "--exec", unix_path]).stdout
    return None


def cross(tmp):
    source = tmp / "main.blyx"
    source.write_text("fn main() { println!(19 + 23); }")
    out = tmp / "cross"
    flags = [CLI, "build", "--target", LINUX, "--backend", "direct", "--incremental", source, "-o", out]
    run(flags, clean=True)
    first = out.read_bytes()
    assert first[:4] == b"\x7fELF" and first[18:20] == b"\x3e\x00"
    mtime = out.stat().st_mtime_ns
    assert b"reused verified direct" in run(flags, clean=True).stderr
    assert out.stat().st_mtime_ns == mtime
    assert execute_linux(out) in (None, b"42\n")
    # A damaged executable cannot be accepted as a hit.
    out.write_bytes(b"damaged")
    assert b"reused verified" not in run(flags, clean=True).stderr and out.read_bytes() == first
    source.write_text("fn main() { println!(19 + 24); }")
    assert b"reused verified" not in run(flags, clean=True).stderr and out.read_bytes() != first
    assert execute_linux(out) in (None, b"43\n")
    musl = [x if x != LINUX else "x86_64-unknown-linux-musl" for x in flags]
    assert b"reused verified" not in run(musl, clean=True).stderr
    # Target and linker are checked before an existing output can be changed.
    before = out.read_bytes()
    for options in (["--target", "aarch64-unknown-linux-gnu"], ["--linker", "absent"]):
        run(flags + options, success=False)
        assert out.read_bytes() == before
    source.write_text("fn main() { ??? }")
    run(flags, success=False)
    assert out.read_bytes() == before
    source.write_text("fn main() { println!(42); }")
    with concurrent.futures.ThreadPoolExecutor(max_workers=3) as pool:
        list(pool.map(lambda _: run(flags), range(3)))
    assert run(flags).stderr.strip() == b"incremental: reused verified direct executable"
    assert execute_linux(out) in (None, b"42\n")
    # An implicit project source still works with --target placed before the path options.
    (tmp / "Blyx.toml").write_text('[package]\nname="scope"\nversion="0.1.0"\n')
    standalone = tmp / "implicit-project"
    run([CLI, "build", "--target", LINUX, "--backend", "direct", "-o", standalone], cwd=tmp, clean=True)
    assert standalone.read_bytes() == first


def imports(tmp):
    source = tmp / "main.blyx"
    module = tmp / "nested.blyx"
    (tmp / "reader.blyx").write_text("use nested; pub fn value() -> i64 { return inner(); }")
    source.write_text("use reader; fn main() { println!(value()); }")
    module.write_text("pub fn inner() -> i64 { return 11; }")
    out = tmp / f"native{SUFFIX}"
    flags = [CLI, "build", "--backend", "rustc", "--target", "host", "--incremental", source, "-o", out]
    assert b"rustc dependency tracking" in run(flags).stderr
    assert run([out], clean=True).stdout == b"11\n"
    assert list((tmp / ".blyx-build").glob("*/rustc-*/blyx_program-*")), "rustc did not create a dependency graph"
    module.write_text("pub fn inner() -> i64 { return 29; }")
    run(flags)
    assert run([out], clean=True).stdout == b"29\n"
    module.write_text("pub fn inner() -> i64 { return missing(); }")
    run(flags, success=False)
    assert run([out], clean=True).stdout == b"29\n"
    module.unlink()
    run(flags, success=False)
    assert run([out], clean=True).stdout == b"29\n"


def selfhost(tmp):
    if platform.system() not in ("Windows", "Linux") or platform.machine().lower() not in ("x86_64", "amd64"):
        return
    source = tmp / "main.blyx"
    secondary = tmp / "calc.blyx"
    source.write_text("fn main() { println!(answer()); }")
    secondary.write_text("fn answer() -> i64 { return 12; }")
    app = tmp / f"selfhost{SUFFIX}"
    flags = [CLI, "build", "--backend", "selfhost", "--incremental", source, secondary, "-o", app]
    run(flags, clean=True)
    assert run([app], clean=True).stdout == b"12\n"
    assert b"reused verified self-hosted" in run(flags, clean=True).stderr
    secondary.write_text("fn answer() -> i64 { return 17; }")
    assert b"reused verified" not in run(flags, clean=True).stderr
    assert run([app], clean=True).stdout == b"17\n"


with tempfile.TemporaryDirectory(prefix="blyx-build-") as temp:
    tmp = Path(temp)
    cross(tmp)
    imports(tmp)
    selfhost(tmp)
    print("Passed cross-target ELF, exact cache hits, dirty imports, corrupt output, failed and concurrent builds.")
