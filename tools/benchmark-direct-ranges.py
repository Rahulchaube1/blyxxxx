"""Compare identical scoped source and equivalent counted loops on two Direct releases."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import statistics
import struct
import subprocess
import tempfile
import time


LOOPS = {
    "while": "let mut i=0; while i<n { total+=i&7; i+=1; }",
    "for": "for i in 0..n { total+=i&7; }",
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("previous", type=Path)
    parser.add_argument("current", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    compilers = [args.previous.resolve(), args.current.resolve()]
    env = {**os.environ, "PATH": ""}
    result = {"os": platform.platform(), "machine": platform.machine(), "compilers": [], "scopes": [], "loops": {}}
    with tempfile.TemporaryDirectory() as directory:
        folder = Path(directory)
        suffix = ".exe" if os.name == "nt" else ""

        def build(compiler, name, program):
            binary = folder / (name + suffix)
            src = folder / (name + ".blyx")
            src.write_text(program, encoding="ascii")
            subprocess.run([compiler, "build", src, "-o", binary], check=True, env=env, timeout=30)
            binary.chmod(0o755)
            return binary

        for number, compiler in enumerate(compilers):
            version = subprocess.check_output([compiler, "--version"], env=env).decode().strip()
            result["compilers"].append({"version": version, "sha256": hashlib.sha256(compiler.read_bytes()).hexdigest()})
            for scopes in [1, 32, 512]:
                source = "fn main(){ let mut total=0;" + "{let item=9; total+=item;}" * scopes + "println!(total);}"
                binary = build(compiler, f"scopes-{number}-{scopes}", source)
                assert subprocess.check_output([binary], env=env) == f"{scopes * 9}\n".encode()
                code = binary.read_bytes()
                prologue = bytes.fromhex("55 48 89 e5 48 81 ec")
                frame = struct.unpack_from("<I", code, code.rindex(prologue) + len(prologue))[0]
                result["scopes"].append({"compiler": version, "sequential_blocks": scopes,
                                         "stack_frame_bytes": frame, "executable_bytes": len(code)})
        binaries = {}
        for name, index, loop in [("previous_while", 0, "while"), ("current_while", 1, "while"), ("current_for", 1, "for")]:
            source = "fn sum(n:i64)->i64 { let mut total=0;" + LOOPS[loop] + "return total;} fn main(){println!(sum(10000000));}"
            binaries[name] = build(compilers[index], name, source)
            result["loops"][name] = {"samples_ms": []}
        # Every measured process computes the same sum. Rotate ordering and drop the warm-up round.
        keys = list(binaries)
        for r in range(10):
            for name in keys[r % 3:] + keys[:r % 3]:
                start = time.perf_counter_ns()
                output = subprocess.check_output([binaries[name]], env=env, timeout=30)
                elapsed = (time.perf_counter_ns() - start) / 1e6
                assert output == b"35000000\n"
                if r:
                    result["loops"][name]["samples_ms"].append(round(elapsed, 4))
        for group in result["loops"].values():
            group["median_ms"] = statistics.median(group["samples_ms"])
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print(args.output, {name: record["median_ms"] for name, record in result["loops"].items()})


if __name__ == "__main__":
    main()
