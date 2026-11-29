"""Exercise Blyx Direct's binary input, file switching and short pipe reads."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import os
from pathlib import Path
import subprocess
import tempfile


def check_short_read(binary, env):
    # The echoed byte must arrive while the write end of stdin is still open.
    with subprocess.Popen([binary], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env) as proc:
        with ThreadPoolExecutor(max_workers=1) as reads:
            try:
                proc.stdin.write(b"A")
                proc.stdin.flush()
                assert reads.submit(proc.stdout.read, 1).result(timeout=10) == b"A"
                proc.stdin.write(b"\xff\x00Z")
                proc.stdin.close()
                assert reads.submit(proc.stdout.read).result(timeout=10) == b"\xff\x00Z"
                assert proc.wait(timeout=10) == 0
            finally:
                if proc.poll() is None:
                    proc.kill()
                    proc.wait()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("compiler", type=Path)
    args = parser.parse_args()
    env = {**os.environ, "PATH": ""}
    source = Path(__file__).resolve().parents[1] / "tests/direct/binary-input.blyx"
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        exe = root / ("read.exe" if os.name == "nt" else "read")
        subprocess.run([args.compiler.resolve(), "build", source, "-o", exe], env=env, timeout=30, check=True)
        payload = bytes(range(256)) * 33
        for length in (0, 1, 4095, 4096, 4097, 8192, 8193):
            data = payload[:length]
            out = subprocess.check_output([exe], input=data, env=env, timeout=15)
            assert out == data, (length, len(out))

        first, second = root / "one.bin", root / "two.bin"
        first.write_bytes(b"XY" + payload)
        second.write_bytes(payload[::-1])
        out = subprocess.check_output([exe, first, root / "missing", second], env=env, timeout=15)
        assert out == b"XY" + payload[::-1]
        with (root / "write-only.bin").open("wb") as invalid_input:
            failed = subprocess.run([exe], stdin=invalid_input, capture_output=True, env=env, timeout=15)
            assert (failed.returncode, failed.stdout) == (4, b""), failed
        check_short_read(exe, env)
    print("PASS: binary input, exact and partial buffers, file switching, read errors and open pipes")


if __name__ == "__main__":
    main()
