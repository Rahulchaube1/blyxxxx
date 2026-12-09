"""Compare the Windows x64 peak working set of two builds of stream_score.blyx."""
import argparse
import ctypes
from ctypes import wintypes
import hashlib
import json
import os
from pathlib import Path
import platform
from statistics import median
import subprocess
import tempfile
import time


SOURCE = Path(__file__).resolve().parents[3] / "examples/numerics/stream_score.blyx"


class ProcessMemoryCounters(ctypes.Structure):
    _fields_ = [("cb", wintypes.DWORD), ("PageFaultCount", wintypes.DWORD)] + [
        (name, ctypes.c_size_t) for name in (
            "PeakWorkingSetSize", "WorkingSetSize", "QuotaPeakPagedPoolUsage",
            "QuotaPagedPoolUsage", "QuotaPeakNonPagedPoolUsage", "QuotaNonPagedPoolUsage",
            "PagefileUsage", "PeakPagefileUsage",
        )
    ]


def sample(exe, env, counters):
    start = time.perf_counter_ns()
    with subprocess.Popen([exe], env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as proc:
        try:
            out, err = proc.communicate(timeout=30)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.communicate()
            raise
        elapsed = (time.perf_counter_ns() - start) / 1e6
        if (proc.returncode, out, err) != (0, b"55000000\n", b""):
            raise RuntimeError((proc.returncode, out, err))
        memory = ProcessMemoryCounters()
        memory.cb = ctypes.sizeof(memory)
        # CPython retains the Windows process handle until the Popen object is released.
        if not counters(int(proc._handle), ctypes.byref(memory), memory.cb):
            raise ctypes.WinError(ctypes.get_last_error())
        return {"peak_working_set_bytes": memory.PeakWorkingSetSize, "elapsed_ms": round(elapsed, 3)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    if os.name != "nt":
        parser.error("This harness uses the Windows process working-set counters.")
    import winreg

    counters = ctypes.WinDLL("psapi", use_last_error=True).GetProcessMemoryInfo
    counters.argtypes = (wintypes.HANDLE, ctypes.POINTER(ProcessMemoryCounters), wintypes.DWORD)
    counters.restype = wintypes.BOOL
    with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0") as key:
        cpu = winreg.QueryValueEx(key, "ProcessorNameString")[0].strip()
    record = {"os": platform.platform(), "cpu": cpu, "source_sha256": hashlib.sha256(SOURCE.read_bytes()).hexdigest(),
              "rows": 1000000, "expected_stdout": "55000000\n", "builds": {}}
    env = {**os.environ, "PATH": ""}
    with tempfile.TemporaryDirectory() as tmp:
        for label, compiler in (("before", args.before), ("after", args.after)):
            exe = Path(tmp) / (label + ".exe")
            subprocess.run([compiler.resolve(), "build", SOURCE, "-o", exe], env=env, check=True, timeout=60)
            sample(exe, env, counters)
            record["builds"][label] = {"compiler_sha256": hashlib.sha256(compiler.read_bytes()).hexdigest(),
                                       "program_sha256": hashlib.sha256(exe.read_bytes()).hexdigest(), "samples": []}
        for index in range(9):
            order = ("before", "after") if index % 2 == 0 else ("after", "before")
            for label in order:
                rows = record["builds"][label]["samples"]
                rows.append(sample(Path(tmp) / (label + ".exe"), env, counters))
    for build in record["builds"].values():
        for metric in ("peak_working_set_bytes", "elapsed_ms"):
            build["median_" + metric] = median(row[metric] for row in build["samples"])
    result = json.dumps(record, indent=2) + "\n"
    if args.output:
        args.output.write_bytes(result.encode("utf-8"))
    else:
        print(result, end="")


if __name__ == "__main__":
    main()
