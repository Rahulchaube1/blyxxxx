"""Measure one output-checked vector program on Linux x86-64."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import random
import shutil
import statistics
import subprocess
import sys
import tempfile
import time


HERE = Path(__file__).resolve().parent
NATIVE_RUNS = 7
PYTHON_RUNS = 3


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def executable(name):
    path = shutil.which(name)
    if path is None:
        raise SystemExit(f"Install {name} and put it on PATH to run this comparison.")
    return path


def write_program(target, a, b):
    program = (HERE / "score.blyx.in").read_text()
    program = program.replace("LEFT_VALUES", ",".join(map(str, a)))
    program = program.replace("RIGHT_VALUES", ",".join(map(str, b)))
    target.write_text(program)


def make_input(target):
    scales = [1 + (index * 17) % 29 for index in range(1024)]
    a = [float(s) for s in scales for _ in range(4)]
    b = [(-v if i % 4 == 3 else v) for i, v in enumerate(a)]
    write_program(target, a, b)
    # dot = 2*sum(s²), squared distance = 4*sum(s²), cosine = 1/2.
    # Alternating the vectors gives left-hand sums of 4*sum(s) and 2*sum(s).
    return 10000 * (6 * sum(s * s for s in scales) + 3 * sum(scales)) + 5000


def measure_fractional(folder, compiler, env):
    source = folder / "fractional.blyx"
    binary = folder / "fractional"
    a = [((i * 37) % 257 - 128) / 79 + 0.1 for i in range(4096)]
    b = [((i * 53) % 251 - 125) / 83 - 0.2 for i in range(4096)]
    write_program(source, a, b)
    dot = math.fsum(x * y for x, y in zip(a, b))
    distance = math.fsum((x - y) ** 2 for x, y in zip(a, b))
    cosine = dot / (math.hypot(*a) * math.hypot(*b))
    expected = 10000 * math.fsum([dot, distance, cosine, math.fsum(a) / 2, math.fsum(b) / 2])
    subprocess.run([compiler, "build", source, "-o", binary], env=env, check=True, timeout=120)
    binary.chmod(0o755)
    samples = []
    tolerance = 2e-11
    for run in range(NATIVE_RUNS + 1):
        start = time.perf_counter_ns()
        result = subprocess.run([binary], env=env, check=True, capture_output=True, timeout=90)
        duration = (time.perf_counter_ns() - start) / 1e6
        observed = float(result.stdout.strip())
        if result.stderr or not math.isclose(observed, expected, rel_tol=tolerance, abs_tol=0):
            raise ValueError(f"Fractional input: expected {expected}, received {result.stdout!r} {result.stderr!r}")
        if run:
            samples.append(duration)
    return {"expected_checksum": expected, "observed_checksum": observed, "relative_tolerance": tolerance,
            "input_sha256": digest(source), "wall_ms": samples, "median_ms": statistics.median(samples)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compiler", type=Path, required=True, help="Released blyxc-selfhost binary")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if sys.platform != "linux" or platform.machine() != "x86_64":
        raise SystemExit("This workload targets Linux x86-64.")
    cpu = min(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {cpu})
    compiler = args.compiler.resolve(strict=True)
    gxx, rustc, go = [executable(name) for name in ("g++", "rustc", "go")]
    clean_path = {**os.environ, "PATH": ""}
    with tempfile.TemporaryDirectory() as temp:
        folder = Path(temp)
        source = folder / "score.blyx"
        expected = make_input(source)
        for name in ("reference.cpp", "reference.rs", "reference.go", "reference.py"):
            shutil.copyfile(HERE / name, folder / name)
        builds = {
            "blyx": [str(compiler), "build", "score.blyx", "-o", "blyx"],
            "cpp": [gxx, "-O3", "-march=native", "reference.cpp", "-o", "cpp"],
            "cpp_fast_math": [gxx, "-O3", "-march=native", "-ffast-math", "reference.cpp", "-o", "cpp_fast_math"],
            "rust": [rustc, "-C", "opt-level=3", "-C", "target-cpu=native", "reference.rs", "-o", "rust"],
            "go": [go, "build", "-o", "go", "reference.go"],
        }
        commands = {}
        for name, command in builds.items():
            subprocess.run(command, cwd=folder, check=True, timeout=180, env=clean_path if name == "blyx" else None)
            path = folder / name
            if name == "blyx":
                path.chmod(0o755)
            commands[name] = [str(path)]
        commands["python"] = [sys.executable, "-B", str(folder / "reference.py")]

        def elapsed(name):
            start = time.perf_counter_ns()
            run = subprocess.run(commands[name], cwd=folder, env=clean_path, check=True,
                                 capture_output=True, timeout=90)
            duration = (time.perf_counter_ns() - start) / 1e6
            if run.stderr or float(run.stdout.strip()) != expected:
                raise ValueError(f"{name}: expected {expected}, received {run.stdout!r} {run.stderr!r}")
            return duration

        for name in commands:
            elapsed(name)
        samples = {name: [] for name in commands}
        order = []
        rng = random.Random(501)
        for lap in range(NATIVE_RUNS):
            names = [name for name in commands if name != "python" or lap < PYTHON_RUNS]
            rng.shuffle(names)
            for name in names:
                samples[name].append(elapsed(name))
                order.append(name)
        cpuinfo = Path("/proc/cpuinfo").read_text().splitlines()
        model = next(row.split(":", 1)[1].strip() for row in cpuinfo if row.startswith("model name"))
        flags = next(row.split(":", 1)[1].split() for row in cpuinfo if row.startswith("flags"))
        versions = {}
        for name, cmd in {"blyx": [compiler, "--version"], "cpp": [gxx, "--version"],
                          "rust": [rustc, "-V"], "go": [go, "version"], "python": [sys.executable, "-V"]}.items():
            versions[name] = subprocess.check_output(cmd, text=True).splitlines()[0]
        builds["blyx"][0] = "blyxc-selfhost"
        for name in ("cpp", "cpp_fast_math", "rust", "go"):
            builds[name][0] = Path(builds[name][0]).name
        report = {
            "os": platform.system(), "kernel": platform.release(), "cpu": model, "logical_cpu": cpu,
            "cpu_features": [flag for flag in ("sse2", "avx2", "fma") if flag in flags],
            "versions": versions, "compiler_sha256": digest(compiler), "compiler_bytes": compiler.stat().st_size,
            "columns": 4096, "passes": 10000, "expected_checksum": expected,
            "blyx_input_sha256": digest(source), "build_commands": builds, "warmups_per_program": 1,
            "native_binary_bytes": {name: (folder / name).stat().st_size for name in builds},
            "sample_order": order, "wall_ms": samples,
            "median_ms": {name: statistics.median(series) for name, series in samples.items()},
        }
        report["fractional_blyx"] = measure_fractional(folder, compiler, clean_path)
        ticker = folder / "deadlines"
        subprocess.run([compiler, "build", HERE / "deadlines.blyx", "-o", ticker],
                       check=True, env=clean_path, timeout=30)
        ticker.chmod(0o755)
        lateness = [int(line) for line in subprocess.check_output(
            [ticker], env=clean_path, timeout=10).splitlines()]
        if len(lateness) != 64 or min(lateness) < 0:
            raise ValueError(f"Invalid deadline observations: {lateness}")
        report["ticker"] = {"interval_ns": 2000000, "lateness_ns": lateness}
    args.output.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps({"checksum": expected, "median_ms": report["median_ms"]}))


if __name__ == "__main__":
    main()
