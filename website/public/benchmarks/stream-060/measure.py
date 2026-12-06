"""Linux x86-64: python3 measure.py /absolute/path/to/blyxc > samples.json"""
import hashlib
import json
import os
from pathlib import Path
import platform
import random
import statistics
import subprocess
import sys
import tempfile
import time

sources = Path(__file__).resolve().parent
compiler = str(Path(sys.argv[1]).resolve())
names = ("Blyx", "C", "Python")
cpu = min(os.sched_getaffinity(0))
os.sched_setaffinity(0, {cpu})
rng = random.Random(20261206)
report = {
    "os": platform.platform(), "cpu": next(line.split(":", 1)[1].strip()
        for line in Path("/proc/cpuinfo").read_text().splitlines() if line.startswith("model name")),
    "logical_cpu": cpu, "blyxc": subprocess.check_output([compiler, "--version"], text=True).strip(),
    "python": platform.python_version(), "cc": subprocess.check_output(["cc", "--version"], text=True).splitlines()[0],
    "source_sha256": {f: hashlib.sha256((sources / f).read_bytes()).hexdigest()
                      for f in ("meter.blyx", "meter.c", "meter.py")}, "runs": []
}
with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp)
    for n in (1000000, 10000000):
        for filename in report["source_sha256"]:
            (work / filename).write_text((sources / filename).read_text().replace("10000000", str(n)))
        subprocess.run([compiler, "build", "meter.blyx", "--backend", "selfhost", "-o", "meter-blyx"],
                       cwd=work, check=True, stdout=sys.stderr)
        subprocess.run(["cc", "-O2", "meter.c", "-o", "meter-c"], cwd=work, check=True)
        commands = {"Blyx": ["./meter-blyx"], "C": ["./meter-c"], "Python": [sys.executable, "meter.py"]}
        wraps = 37 * n // 1024
        expected = [wraps, 37 * (n - wraps) + 987 * wraps]
        def run(command):
            start = time.perf_counter_ns()
            out = subprocess.check_output(command, cwd=work)
            elapsed = (time.perf_counter_ns() - start) / 1e6
            if list(map(int, out.split())) != expected:
                raise ValueError((command, out, expected))
            return elapsed
        samples = {name: [] for name in names}
        memory = {name: [] for name in names}
        for name in names:
            run(commands[name])
        for repeat in range(7):
            order = list(names)
            rng.shuffle(order)
            for name in order:
                samples[name].append(run(commands[name]))
        for name in names:
            for repeat in range(3):
                run(["/usr/bin/time", "-f", "%M", "-o", "rss.txt", *commands[name]])
                memory[name].append(int((work / "rss.txt").read_text().strip()))
            report["runs"].append({"readings": n, "implementation": name, "expected": expected,
                "wall_ms": samples[name], "median_ms": statistics.median(samples[name]),
                "peak_rss_kib": memory[name], "median_rss_kib": statistics.median(memory[name])})
print(json.dumps(report, indent=2))
