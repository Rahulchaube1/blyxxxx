"""Compare native signed-i64 bit operations with independent integer results on the host."""
import argparse
import os
from pathlib import Path
import subprocess
import tempfile


ROOT = Path(__file__).resolve().parents[1]
MASK = (1 << 64) - 1


def signed(value):
    return (value + (1 << 63)) % (1 << 64) - (1 << 63)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("compiler", type=Path)
    compiler = parser.parse_args().compiler.resolve()
    env = {**os.environ, "PATH": ""}

    def run(executable, *args, data=b""):
        return subprocess.run([executable, *args], input=data, capture_output=True, env=env, timeout=30)

    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)
        target = folder / ("program.exe" if os.name == "nt" else "program")

        def execute(src):
            made = run(compiler, data=src)
            assert made.returncode == 0 and not made.stderr, made.stderr
            target.write_bytes(made.stdout)
            target.chmod(0o755)
            return run(target)

        for src, expected in [
            ("examples/direct/packed-reading.blyx", b"ready: true\nchannel: 10\nreading: 300\nready after toggle: false\n"),
            ("tests/direct/integer-bits.blyx", b"8\n11\n90\n12345\n-9223372036854775808\n9223372036854775807\n"
             b"-9223372036854775808\n-2\n-2\n-1\n8\n8\n3\ntrue\nfalse\ntrue\n"),
        ]:
            result = execute((ROOT / src).read_bytes())
            assert (result.returncode, result.stdout, result.stderr) == (0, expected, b""), (src, result)

        expressions = []
        for value in [-(1 << 63), -(1 << 63) + 1, -19, -1, 0, 1, 0x55aa, (1 << 63) - 1]:
            for mask in [0, -1, 0x55aa]:
                expressions.extend([(f"{value} & {mask}", value & mask), (f"{value} | {mask}", value | mask),
                                    (f"{value} ^ {mask}", value ^ mask)])
            for shift in [0, 1, 31, 32, 62, 63]:
                expressions.extend([(f"{value} << {shift}", signed((value << shift) & MASK)),
                                    (f"{value} >> {shift}", value >> shift)])
            for prefix, spec in [("0b", "b"), ("0o", "o"), ("", "d"), ("0x", "x")]:
                literal = ("-" if value < 0 else "") + prefix + format(abs(value), "_" + spec) + "i64"
                expressions.append((literal, value))
        code = "fn main(){\n" + "".join(f"println!({a});\n" for a, _ in expressions) + "}"
        expected = "".join(f"{v}\n" for _, v in expressions).encode()
        result = execute(code.encode())
        assert (result.returncode, result.stdout, result.stderr) == (0, expected, b"")

        for operator in ["<<", ">>"]:
            for amount in [-(1 << 63), -1, 64, 65, (1 << 63) - 1]:
                result = execute(f"fn shift(n:i64)->i64{{7 {operator} n}} fn main(){{println!(shift({amount}));}}".encode())
                assert (result.returncode, result.stdout) == (4, b""), (operator, amount, result)

        for literal, bad_index, reason in [
            ("0b102", 4, "invalid digit or suffix"), ("0o78", 3, "invalid digit or suffix"),
            ("0xg", 2, "invalid digit or suffix"), ("12z", 2, "invalid digit or suffix"),
            ("0x", 2, "expected a digit"), ("0b___", 5, "expected a digit"),
            ("9223372036854775808", 18, "integer literal exceeds i64"), ("-0x8000000000000001", 18, "integer literal exceeds i64"),
            ("0x8000000000000000", 17, "integer literal exceeds i64"), ("0b1" + "0"*63, 65, "integer literal exceeds i64"),
            ("1.25e", 5, "expected exponent digits"), ("1e9z", 3, "invalid digit in float exponent"),
        ]:
            prefix = "// sensor\nfn main(){println!("
            diagnostic = run(compiler, "check", data=(prefix + literal + ");}").encode())
            offset = len(prefix) + bad_index
            assert diagnostic.returncode == 1 and not diagnostic.stdout, (literal, diagnostic)
            assert reason.encode() in diagnostic.stderr and f"source byte {offset} (line 2, column {offset-9})".encode() in diagnostic.stderr, (literal, diagnostic)
        for expression in ['true & false', '"x" | "y"', '3 >> true', 'true << 1']:
            result = run(compiler, "check", data=f"fn main(){{println!({expression});}}".encode())
            assert result.returncode == 1 and not result.stdout and b"type mismatch" in result.stderr, expression
    print(f"PASS: {len(expressions)} integer oracle comparisons, 10 shift traps, 12 source locations, "
          "4 type errors and 2 programs")


if __name__ == "__main__":
    main()
