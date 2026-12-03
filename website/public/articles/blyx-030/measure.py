"""Compare two ways to run the same Blyx 0.3.0 numerical program.

Save direction-batch.blyx and this file in one directory. Run
python measure.py /absolute/path/to/blyxc to print the raw JSON measurements.
Only Python, the published Cargo CLI, rustc and a host linker are required.
"""

import argparse
from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import os
import platform
import shutil
import statistics
import subprocess
import tempfile
import time


def execute(command):
    return subprocess.run(command, check=True, capture_output=True, timeout=120)


def timed(command):
    start = time.perf_counter_ns()
    result = execute(command)
    elapsed = (time.perf_counter_ns() - start) / 1_000_000
    if result.stdout.splitlines() != [b"10000"] or result.stderr:
        raise RuntimeError("The batch must print 10000 and write nothing to stderr.")
    return round(elapsed, 3)


def cpu_name():
    if os.name == "nt":
        import winreg
        key = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0"
        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, key) as handle:
            return winreg.QueryValueEx(handle, "ProcessorNameString")[0].strip()
    return platform.processor() or platform.machine()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("compiler", help="Path to blyxc, or blyxc on PATH")
    options = parser.parse_args()
    compiler = Path(shutil.which(options.compiler) or options.compiler).resolve()
    version = execute([str(compiler), "--version"]).stdout.decode().strip()
    if version != "blyxc 0.3.0":
        parser.error("Use the Cargo numerical CLI version 0.3.0")
    source = Path(__file__).with_name("direction-batch.blyx").resolve()
    samples = {"interpreter": [], "native_executable": []}
    with tempfile.TemporaryDirectory(prefix="blyx-direction-batch-") as temp:
        native = Path(temp) / ("direction-batch.exe" if os.name == "nt" else "direction-batch")
        execute([str(compiler), "build", str(source), "-o", str(native)])
        commands = {
            "interpreter": [str(compiler), "run", str(source)],
            "native_executable": [str(native)],
        }
        for turn in range(11):
            order = list(commands) if turn % 2 == 0 else list(reversed(commands))
            for mode in order:
                elapsed = timed(commands[mode])
                if turn >= 2:
                    samples[mode].append(elapsed)
    results = {
        "recorded_at_utc": datetime.now(timezone.utc).isoformat(),
        "platform": platform.platform(), "cpu": cpu_name(),
        "compiler": version, "compiler_sha256": hashlib.sha256(compiler.read_bytes()).hexdigest(),
        "rustc": execute(["rustc", "--version"]).stdout.decode().strip(),
        "source_sha256": hashlib.sha256(source.read_bytes()).hexdigest(),
        "package_checksum": "f3cbfd7bb509275d98a9b963feb05fb6fe714abb8049ddff4bccfbd9c18b2605",
        "comparisons_per_process": 30000, "checked_stdout": "10000",
        "warmups_per_mode": 2, "samples_per_mode": 9,
        "timing_scope": "Fresh process through stdout capture; order alternates. Native compilation occurs before timing.",
        "samples_ms": samples,
        "median_ms": {name: statistics.median(values) for name, values in samples.items()},
    }
    print(json.dumps(results, indent=2))


if __name__ == "__main__":
    main()
