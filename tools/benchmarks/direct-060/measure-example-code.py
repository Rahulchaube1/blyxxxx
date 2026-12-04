"""Measure the executable code added by branch-count.blyx compared with an empty main."""

import argparse
import json
import os
from pathlib import Path
import struct
import subprocess
import tempfile


def native_code_bytes(path):
    image = path.read_bytes()
    if image.startswith(b"\x7fELF"):
        entry, headers = struct.unpack_from("<QQ", image, 24)
        assert struct.unpack_from("<II", image, headers) == (1, 5)
        _, address, _, size = struct.unpack_from("<QQQQ", image, headers + 8)
        return size - (entry - address)
    assert image[:2] == b"MZ"
    pe = struct.unpack_from("<I", image, 0x3C)[0]
    assert image[pe:pe + 4] == b"PE\0\0"
    first_section = pe + 24 + struct.unpack_from("<H", image, pe + 20)[0]
    assert image[first_section:first_section + 8].rstrip(b"\0") == b".text"
    return struct.unpack_from("<I", image, first_section + 8)[0]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("previous", type=Path)
    parser.add_argument("current", type=Path)
    args = parser.parse_args()
    sample = Path(__file__).resolve().parents[3] / "examples/direct/branch-count.blyx"
    env = {**os.environ, "PATH": ""}
    suffix = ".exe" if os.name == "nt" else ""
    results = {}
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        empty = root / "empty.blyx"
        empty.write_bytes(b"fn main() {}\n")
        for version, compiler in [("0.5.0", args.previous.resolve()), ("0.6.0", args.current.resolve())]:
            actual = subprocess.check_output([compiler, "--version"], env=env, timeout=10).decode().strip()
            assert actual == "blyxc direct " + version, actual
            sizes = {}
            for label, source, expected in [("empty_main", empty, b""), ("branch_count", sample, b"3\n3\n2\n")]:
                exe = root / (label + version + suffix)
                subprocess.run([compiler, "build", source, "-o", exe], env=env, check=True, timeout=30)
                assert subprocess.check_output([exe], env=env, timeout=10) == expected
                sizes[label] = native_code_bytes(exe)
            sizes["added_text_bytes"] = sizes["branch_count"] - sizes["empty_main"]
            results[version] = sizes
    print(json.dumps(results, indent=2))
