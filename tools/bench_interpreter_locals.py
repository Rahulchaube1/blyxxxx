"""Compare two blyxc interpreters, including parsing and process startup.

To reproduce, build each revision with `cargo build --locked --release -p blyxc`,
then pass the two executables to this script in baseline, candidate order.
"""

import argparse
import hashlib
import json
import platform
import statistics
import subprocess
import tempfile
import time
from datetime import datetime, timezone
from pathlib import Path


SAMPLES = 200_000


def cases():
    loop = """fn main() {
    let mut i = 0;
    let mut energy = 0;
    while i < COUNT {
        let reading = (i % 101) - 50;
        energy += reading * reading;
        i += 1;
    }
    println!(energy);
}""".replace("COUNT", str(SAMPLES))
    expected = sum((i % 101 - 50) ** 2 for i in range(SAMPLES))
    yield "sensor_energy", loop, expected

    nested = """fn center(i: i64) -> i64 { (i % 101) - 50 }
fn energy_at(i: i64) -> i64 { let reading = center(i); reading * reading }
fn main() {
    let mut i = 0;
    let mut energy = 0;
    while i < COUNT { energy += energy_at(i); i += 1; }
    println!(energy);
}""".replace("COUNT", str(SAMPLES))
    yield "sensor_energy_functions", nested, expected

    # Repeatedly read from both ends of a large generated feature set.
    features = "\n".join(f"    let feature_{i} = {i};" for i in range(128))
    wide = f"""fn main() {{
{features}
    let mut i = 0;
    let mut total = 0;
    while i < {SAMPLES} {{ total += feature_1 + feature_126; i += 1; }}
    println!(total);
}}"""
    yield "wide_scope", wide, SAMPLES * 127


def sample(executable, path, expected):
    started = time.perf_counter_ns()
    output = subprocess.check_output(
        [executable, "run", path, "--max-steps", "10000000"], text=True
    ).strip()
    duration = (time.perf_counter_ns() - started) / 1_000_000
    if output != str(expected):
        raise ValueError(f"{executable} printed {output!r}, expected {expected}")
    return duration


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--baseline-revision", help="Git revision used for the first binary")
    parser.add_argument("--candidate-revision", help="Git revision used for the second binary")
    parser.add_argument("--cpu-model", default=platform.processor() or platform.machine())
    parser.add_argument("--output", type=Path, help="Write the JSON report to this file")
    args = parser.parse_args()
    executables = [args.baseline.resolve(), args.candidate.resolve()]
    started_at = datetime.now(timezone.utc).isoformat()
    results = {}
    with tempfile.TemporaryDirectory() as directory:
        for name, source, expected in cases():
            path = Path(directory) / f"{name}.blyx"
            path.write_text(source, encoding="utf-8")
            timings = [[], []]
            for turn in range(11):
                for index in (turn % 2, 1 - turn % 2):
                    elapsed = sample(executables[index], path, expected)
                    if turn >= 2:
                        timings[index].append(round(elapsed, 3))
            before, after = map(statistics.median, timings)
            results[name] = {
                "output": expected, "baseline_ms": timings[0], "candidate_ms": timings[1],
                "baseline_median_ms": before, "candidate_median_ms": after,
                "speedup": round(before / after, 3),
            }
    builds = {}
    for label, revision, executable in zip(
        ("baseline", "candidate"), (args.baseline_revision, args.candidate_revision), executables
    ):
        builds[label] = {
            "revision": revision,
            "version": subprocess.check_output([executable, "--version"], text=True).strip(),
            "size_bytes": executable.stat().st_size,
            "sha256": hashlib.sha256(executable.read_bytes()).hexdigest(),
        }
    report = json.dumps({
        "started_at": started_at, "iterations": SAMPLES, "warmups": 2, "samples": 9,
        "platform": platform.platform(), "cpu": args.cpu_model,
        "timer": "wall clock per fresh process, including source parsing and stdout collection",
        "order": "alternating baseline first and candidate first for each pair",
        "builds": builds, "results": results,
    }, indent=2)
    if args.output:
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(report + "\n", encoding="utf-8")
    else:
        print(report)


if __name__ == "__main__":
    main()
