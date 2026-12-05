"""Verify or export the position-independent binary64 formatter emitted from the Blyx source."""

import argparse
from pathlib import Path
import struct
import subprocess

ROOT = Path(__file__).resolve().parents[3]
BLOB = ROOT / "compiler/blyxc/bootstrap/runtime/format-f64-x86_64.bin"
DOT_BLOB = ROOT / "compiler/blyxc/bootstrap/runtime/cosine-normal-dot-x86_64.bin"
MARKER = b"BlyxF64\0"


def emitted_formatter(compiler, marker=MARKER):
    program = b"fn main() { println!(1.0); }\n"
    image = subprocess.check_output(
        [compiler], input=program, env={"PATH": ""}, timeout=20
    )
    assert image.count(marker) == 1
    start = image.index(marker) + len(marker)
    (size,) = struct.unpack_from("<I", image, start)
    code = image[start + 4 : start + 4 + size]
    assert len(code) == size and code.endswith(b"\xc3")
    return code


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("compiler", type=Path)
    parser.add_argument(
        "--write",
        action="store_true",
        help="refresh the checked-in hosted compiler copy",
    )
    args = parser.parse_args()
    for path, marker in [(BLOB, MARKER), (DOT_BLOB, b"BlyxCDOT")]:
        blob = emitted_formatter(args.compiler.resolve(), marker)
        if args.write:
            path.write_bytes(blob)
        assert path.read_bytes() == blob, f"{path.name} differs from the Blyx source"
        print(f"Verified {len(blob)} bytes of {path.name}")
