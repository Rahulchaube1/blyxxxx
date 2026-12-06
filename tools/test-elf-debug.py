"""Resolve machine addresses from a Blyx executable using the system's GNU binutils."""
import argparse
import os
import re
import subprocess
import tempfile
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("compiler", type=Path)
parser.add_argument("--wsl", action="store_true", help="run Linux binutils and ELF through Ubuntu on Windows")
args = parser.parse_args()
cli = args.compiler.resolve()


def invoke(command, *, clean=False, ok=True):
    env = os.environ.copy()
    if clean:
        env["PATH"] = ""
    process = subprocess.run(list(map(str, command)), capture_output=True, text=True, env=env, timeout=40)
    if (process.returncode == 0) != ok:
        raise AssertionError(f"{command}: exit {process.returncode}\n{process.stdout}\n{process.stderr}")
    return process


def linux(*command):
    prefix = ["wsl.exe", "-d", "Ubuntu", "--exec"] if args.wsl else []
    return invoke(prefix + list(command)).stdout


def linux_path(path):
    return linux("wslpath", "-u", path).strip() if args.wsl else str(path)


source = """fn twice(n: i64) -> i64 {
    let doubled = n + n;
    return doubled;
}
fn main() {
    let x = twice(10);
    if x > 9 {
        println!(x);
    }
}
"""
with tempfile.TemporaryDirectory(prefix="blyx-native-lines-") as temporary:
    root = Path(temporary)
    path = root / "example.blyx"
    path.write_text(source, encoding="utf-8")
    app = root / "example"
    flags = [cli, "build", "--target", "x86_64-unknown-linux-gnu", "--backend", "direct", "--incremental", "-o", app]
    invoke(flags + [path], clean=True)
    release_bytes = app.read_bytes()
    assert b".debug_line" not in release_bytes
    assert "reused verified" not in invoke(flags + ["-g", path], clean=True).stderr
    debug_bytes = app.read_bytes()
    assert b".debug_line" in debug_bytes
    assert "reused verified" in invoke(flags + ["--debuginfo", path], clean=True).stderr
    exe = linux_path(app)
    assert linux(exe) == "20\n"
    decoded = linux("readelf", "--debug-dump=decodedline", "--wide", exe)
    raw_info = linux("readelf", "--debug-dump=info", exe)
    assert "DW_TAG_compile_unit" in raw_info and raw_info.count("DW_TAG_subprogram") == 2
    rows = [(int(n), addr) for n, addr in re.findall(r"example\.blyx\s+([0-9]+)\s+(0x[0-9a-fA-F]+)", decoded)]
    expected = {2: "twice", 3: "twice", 6: "main", 7: "main", 8: "main"}
    assert expected.keys() <= {line for line, _ in rows}, decoded
    addresses = [addr for line, addr in rows if line in expected]
    result = linux("addr2line", "-f", "-e", exe, *addresses).splitlines()
    assert len(result) == 2 * len(addresses)
    for (line, _), function, location in zip((row for row in rows if row[0] in expected), result[::2], result[1::2]):
        assert function == expected[line] and location.endswith(f"example.blyx:{line}"), (function, location, line)
    # The runtime entry point has no corresponding Blyx instruction.
    assert linux("addr2line", "-e", exe, "0x401000").strip() == "??:0"
    # The canonical source path is part of the key when it is embedded in the output.
    second = root / "another.blyx"
    second.write_text(source, encoding="utf-8")
    assert "reused verified" not in invoke(flags + ["-g", second], clean=True).stderr
    assert "another.blyx" in linux("readelf", "--debug-dump=decodedline", "--wide", exe)
    for backend in ("rustc", "selfhost"):
        failure = invoke(flags + ["--backend", backend, "-g", path], clean=True, ok=False)
        assert "native source lines require" in failure.stderr
    assert "reused verified" not in invoke(flags + [path], clean=True).stderr
    assert app.read_bytes() == release_bytes
    print(f"Resolved {len(addresses)} native instruction addresses across two Blyx functions; the program printed 20.")
