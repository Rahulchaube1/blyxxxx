"""Check the recorded output of each Blyx submission candidate through the real CLI."""
import argparse
from pathlib import Path
import subprocess

examples = Path(__file__).resolve().parents[1] / "examples" / "rosetta"
parser = argparse.ArgumentParser()
parser.add_argument("cli", type=Path)
args = parser.parse_args()
cli = args.cli.resolve()
count = 0
for source in sorted(examples.glob("*.blyx")):
    expected = source.with_suffix(".expected.txt").read_text(encoding="utf-8")
    result = subprocess.run([cli, "run", source], timeout=10, capture_output=True,
                            text=True, encoding="utf-8")
    if result.returncode or result.stdout != expected:
        raise SystemExit(f"{source.name} failed ({result.returncode})\n{result.stderr}\nExpected {expected!r}\nReceived {result.stdout!r}")
    count += 1
if not count:
    raise SystemExit("No Rosetta examples found")
print(f"{count} Blyx programs matched their complete expected output.")
