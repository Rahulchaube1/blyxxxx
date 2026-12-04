"""Measure a released CLI, its successor and two generations of the self-hosted compiler."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
from statistics import median
import subprocess
import sys
import tarfile
import tempfile
import time
from urllib.request import urlretrieve

HERE = Path(__file__).resolve().parent
OLD_DIRECT = "https://github.com/Blyx-lang-space/blyx-direct/releases/download/v0.5.0/blyxc-direct-linux-x86_64.tar.gz"
OLD_SHA = "43a9527477e586d44239ed3d7b682a7f9fa173c0612798b5b613d8f000147f34"
REPETITIONS = 9


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def invoke(args, *, bare=False):
    env = {**os.environ, "PATH": ""} if bare else None
    begin = time.perf_counter_ns()
    result = subprocess.run(args, env=env, capture_output=True, text=True, timeout=180)
    elapsed = (time.perf_counter_ns() - begin) / 1e6
    if result.returncode:
        raise RuntimeError(f"{list(map(str, args))}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout.strip(), elapsed


def require(actual, expected):
    if actual != expected:
        raise ValueError(f"expected {expected!r}, got {actual!r}")


def sample(series):
    # Rotate the starting position to distribute effects of runner drift.
    result = {name: [] for name in series}
    names = list(series)
    for iteration in range(REPETITIONS + 2):
        offset = iteration % len(names)
        for name in names[offset:] + names[:offset]:
            value = series[name]()
            if iteration >= 2:
                result[name].append(value)
    return {k: {"samples_ms": v, "median_ms": median(v)} for k, v in result.items()}


def measure(args, temp):
    previous, current = args.previous_cli.resolve(), args.candidate_cli.resolve()
    old_archive = args.previous_direct_archive or temp / "old.tar.gz"
    if args.previous_direct_archive is None:
        urlretrieve(OLD_DIRECT, old_archive)
    require(digest(old_archive), OLD_SHA)
    with tarfile.open(old_archive) as ar:
        for name in ("blyxc", "compiler.blyx"):
            member = next(m for m in ar if m.name.removeprefix("./") == name and m.isfile())
            (temp / name).write_bytes(ar.extractfile(member).read())
    previous_direct = temp / "blyxc"
    previous_direct.chmod(0o755)
    current_source = args.direct_source.resolve()
    old_source = temp / "compiler.blyx"
    stages = []
    compiler = previous_direct
    for index in range(3):
        output = temp / f"self-{index + 1}"
        invoke([compiler, "build", current_source, "-o", output], bare=True)
        stages.append(digest(output))
        compiler = output
    require(stages[1], stages[2])
    current_direct = compiler

    def runner(command, expected):
        def run():
            actual, elapsed = invoke(command)
            require(actual, expected)
            return elapsed
        return run

    def builder(command, output, expected, *, version=False, bare=False):
        def build():
            output.unlink(missing_ok=True)
            _, elapsed = invoke(command + ["-o", output], bare=bare)
            actual, _ = invoke([output, "--version"] if version else [output])
            require(actual, expected)
            return elapsed
        return build

    fixture = HERE / "fibonacci.blyx"
    small = temp / "fib22.blyx"
    large = temp / "fib35.blyx"
    small.write_bytes(fixture.read_bytes())
    large.write_text(fixture.read_text().replace("fib(22)", "fib(35)"))
    programs = {
        "hosted_direct": ([current, "build", "--backend", "direct"], True),
        "hosted_rustc": ([current, "build", "--backend", "rustc"], False),
        "self_previous": ([previous_direct, "build"], True),
        "self_current": ([current_direct, "build"], True),
    }
    build = {}
    runtime = {}
    sizes = {}
    for key, (command, bare) in programs.items():
        binary = temp / ("small-" + key)
        build[key] = builder(command + [small], binary, "17711", bare=bare)
        big = temp / ("large-" + key)
        builder(command + [large], big, "9227465", bare=bare)()
        runtime[key] = runner([big], "9227465")
    python_code = "def fib(n):\n    return n if n < 2 else fib(n-1) + fib(n-2)\nprint(fib(%d))\n"
    py_small = temp / "fib22.py"
    py_large = temp / "fib35.py"
    py_small.write_text(python_code % 22)
    py_large.write_text(python_code % 35)
    runtime["cpython"] = runner([sys.executable, py_large], "9227465")
    vm = sample({"ast_previous": runner([previous, "run", small], "17711"),
                 "bytecode_current": runner([current, "run", small], "17711"),
                 "cpython": runner([sys.executable, py_small], "17711")})
    build_time = sample(build)
    for key in build:
        sizes[key] = (temp / ("small-" + key)).stat().st_size
    # Both compile identical, older source. Running the output checks which compiler was built.
    old_version = invoke([previous_direct, "--version"])[0]
    self_build = {}
    for key, seed in (("self_previous", previous_direct), ("self_current", current_direct)):
        child = temp / ("rebuilt-" + key)
        self_build[key] = builder([seed, "build", old_source], child, old_version, version=True, bare=True)
    bootstrap = sample(self_build)
    # Execute a newly built compiler as a compiler, too.
    for key in self_build:
        builder([temp / ("rebuilt-" + key), "build", small], temp / ("checked-" + key), "17711", bare=True)()
    # Alternate two buffers with operations supported in both releases. Integer-valued
    # coordinates let an independent arbitrary-precision integer oracle check the checksum.
    count, passes = 256, 4096
    initial = [(n % 7) - 3 for n in range(count)]
    other = [(n % 13) - 6 for n in range(count)]
    target = [(n % 11) - 5 for n in range(count)]
    checksum = 0
    for i in range(passes):
        values = other if i % 2 == 0 else initial
        checksum += sum(a * b + (a - b) ** 2 for a, b in zip(values, target))
    def literal(numbers):
        return "[" + ", ".join(f"{n}.0" for n in numbers) + "]"
    vector = temp / "vectors.blyx"
    vector.write_text(f"""fn main() {{
    let mut x = {literal(initial)};
    let mut y = {literal(other)};
    let target = {literal(target)};
    let mut acc = 0.0;
    let mut i = 0;
    while i < {passes} {{
        let tmp = x;
        x = y;
        y = tmp;
        acc += dot(x, target) + squared_distance(x, target);
        i += 1;
    }}
    println!(acc);
}}
""")
    native_vectors = {}
    for key, build_vector in (("previous", [previous, "build"]), ("current", [current, "build", "--backend", "rustc"])):
        output = temp / ("vectors-" + key)
        invoke(build_vector + [vector, "-o", output])
        native_vectors[key] = runner([output], str(checksum))
    vector_times = sample(native_vectors)
    deadline_text, _ = invoke([current, "run", HERE / "deadlines.blyx"])
    lateness = [int(s) for s in deadline_text.splitlines()]
    require(len(lateness), 64)
    if min(lateness) < 0:
        raise ValueError("monotonic deadline completed early")
    cpuinfo = Path("/proc/cpuinfo").read_text()
    cpu = next(line.split(":", 1)[1].strip() for line in cpuinfo.splitlines() if line.startswith("model name"))
    return {
        "schema": 1, "cli_commit": args.cli_commit, "direct_commit": args.direct_commit,
        "workflow_run": os.environ.get("GITHUB_RUN_ID"), "harness_commit": os.environ.get("GITHUB_SHA"),
        "system": platform.platform(),
        "cpu": cpu, "cpu_features": [f for f in ("avx2", "fma") if f in cpuinfo.split()],
        "python": platform.python_version(), "rustc": invoke(["rustc", "--version"])[0],
        "versions": {k: invoke([p, "--version"])[0] for k, p in (
            ("ast_previous", previous), ("bytecode_current", current),
            ("self_previous", previous_direct), ("self_current", current_direct))},
        "sha256": {"old_cli": digest(previous), "current_cli": digest(current),
                   "old_direct_archive": OLD_SHA, "old_direct_source": digest(old_source),
                   "current_direct_source": digest(current_source), "three_bootstrap_stages": stages,
                   "fibonacci_source": digest(fixture)},
        "warmup_processes_per_series": 2, "measured_processes_per_series": REPETITIONS,
        "expected": {"fib22": 17711, "fib35": 9227465},
        "process_fib22": vm, "build_fib22": build_time, "binary_bytes_fib22": sizes,
        "process_fib35": sample(runtime), "rebuild_previous_compiler": bootstrap,
        "vector": {"width": count, "passes": passes, "exact_checksum": checksum, "process": vector_times},
        "deadline_lateness_ns": lateness,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ["previous-cli", "candidate-cli", "direct-source", "output"]:
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("--previous-direct-archive", type=Path)
    parser.add_argument("--cli-commit", required=True)
    parser.add_argument("--direct-commit", required=True)
    options = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="blyx-engines-") as directory:
        report = measure(options, Path(directory).resolve())
    options.output.write_text(json.dumps(report, indent=2) + "\n")
