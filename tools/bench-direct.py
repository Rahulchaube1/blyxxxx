"""Time two self-hosted Blyx Direct compilers on identical input using their file-based build CLI."""

import argparse
import hashlib
import json
import os
import platform
import statistics
import struct
import subprocess
import tempfile
import time
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]


def sha(data):
    return hashlib.sha256(data).hexdigest()


def text_bytes(image):
    if image.startswith(b"MZ"):
        pe = struct.unpack_from("<I", image, 60)[0]
        count = struct.unpack_from("<H", image, pe + 6)[0]
        optional_size = struct.unpack_from("<H", image, pe + 20)[0]
        sections = pe + 24 + optional_size
        for i in range(count):
            header = sections + 40 * i
            if image[header:header + 8].rstrip(b"\0") == b".text":
                return struct.unpack_from("<I", image, header + 8)[0]
    # Direct ELF has a single executable segment starting at file offset zero.
    # Its first 4 KiB contain the headers and alignment padding.
    if image.startswith(b"\x7fELF"):
        offset = struct.unpack_from("<Q", image, 32)[0]
        size, count = struct.unpack_from("<HH", image, 54)
        for i in range(count):
            header = offset + i * size
            if struct.unpack_from("<II", image, header) == (1, 5):
                return struct.unpack_from("<Q", image, header + 32)[0] - 4096
    raise ValueError("missing Direct executable code section")


def executable_output(binary, args, env):
    return subprocess.check_output([binary, *args], env=env, timeout=120)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("compiler_source", type=Path, help="The compiler.blyx shipped with the baseline")
    parser.add_argument("--output", type=Path)
    parser.add_argument("--cpu", default=platform.processor() or platform.machine())
    args = parser.parse_args()
    baseline, candidate = args.baseline.resolve(), args.candidate.resolve()
    env = {**os.environ, "PATH": ""}
    suffix = ".exe" if os.name == "nt" else ""
    report = {
        "platform": platform.platform(), "cpu": args.cpu, "warmups_per_binary": 2,
        "timed_runs_per_binary": 9, "order": "alternate which binary runs first in each pair",
        "metric": "wall-clock milliseconds for a fresh build process (source file to new executable)",
        "binaries": {}, "workloads": {},
    }
    for label, binary in (("baseline", baseline), ("candidate", candidate)):
        image = binary.read_bytes()
        report["binaries"][label] = {"sha256": sha(image), "file_bytes": len(image),
            "code_bytes": text_bytes(image), "version": executable_output(binary, ["--version"], env).decode().strip()}

    with tempfile.TemporaryDirectory() as temp:
        folder = Path(temp)
        generator = folder / ("generate-rules" + suffix)
        executable_output(baseline, ["build", ROOT / "tools/benchmarks/direct-rule-table.blyx", "-o", generator], env)
        rules = folder / "rules.blyx"
        rules.write_bytes(executable_output(generator, [], env))
        field_generator = folder / ("generate-fields" + suffix)
        executable_output(baseline, ["build", ROOT / "tools/benchmarks/direct-field-table.blyx", "-o", field_generator], env)
        fields = folder / "fields.blyx"
        fields.write_bytes(executable_output(field_generator, [], env))
        cases = [
            ("batch_counts", ROOT / "website/public/articles/blyx-direct/batches.blyx", [],
             b"0\n1\n2\n4611686018427387904\n-1\n"),
            ("compiler_source", args.compiler_source.resolve(), ["--version"],
             executable_output(baseline, ["--version"], env)),
            ("scoring_rules_768", rules, [], b"302208\n"),
            ("named_fields_384", fields, [], b"295680\n"),
        ]
        for name, source, invoke, expected in cases:
            raw = source.read_bytes()
            case = {"source_bytes": len(raw), "source_sha256": sha(raw), "expected_stdout": expected.decode()}
            for turn in range(11):
                order = [("baseline", baseline), ("candidate", candidate)]
                for label, binary in order[::1 if turn % 2 == 0 else -1]:
                    target = folder / (f"{name}-{label}-{turn}" + suffix)
                    before = time.perf_counter_ns()
                    executable_output(binary, ["build", source, "-o", target], env)
                    ms = (time.perf_counter_ns() - before) / 1_000_000
                    image = target.read_bytes()
                    if turn == 0:
                        actual = executable_output(target, invoke, env)
                        if actual != expected:
                            raise ValueError(f"{name} {label}: {actual!r}, expected {expected!r}")
                        case[label] = {"sha256": sha(image), "file_bytes": len(image),
                                       "code_bytes": text_bytes(image), "samples_ms": []}
                    elif sha(image) != case[label]["sha256"]:
                        raise ValueError(f"{name} {label}: nondeterministic output")
                    if turn >= 2:
                        case[label]["samples_ms"].append(round(ms, 3))
            for label in ("baseline", "candidate"):
                case[label]["median_ms"] = statistics.median(case[label]["samples_ms"])
            report["workloads"][name] = case
    output = json.dumps(report, indent=2) + "\n"
    if args.output:
        args.output.write_text(output, encoding="utf-8")
    else:
        print(output, end="")


if __name__ == "__main__":
    main()
