"""Exercise native range iteration, scoped stack storage and signed endpoints."""
import argparse
import os
from pathlib import Path
import random
import struct
import subprocess
import tempfile


ROOT = Path(__file__).resolve().parents[1]
MIN = -(1 << 63)
MAX = (1 << 63) - 1
FRAME = bytes.fromhex("55 48 89 e5 48 81 ec")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("compiler", type=Path)
    compiler = parser.parse_args().compiler.resolve()
    env = {**os.environ, "PATH": ""}
    with tempfile.TemporaryDirectory() as temp:
        folder = Path(temp)

        def execute(name, source):
            src = folder / (name + ".blyx")
            src.write_bytes(source)
            binary = folder / (name + (".exe" if os.name == "nt" else ""))
            subprocess.run([compiler, "build", src, "-o", binary], check=True, env=env, timeout=90)
            binary.chmod(0o755)
            result = subprocess.run([binary], check=True, env=env, capture_output=True, timeout=10)
            assert not result.stderr, result
            return result.stdout, binary.read_bytes()

        for name, path, expected in [
            ("windows", "examples/direct/range-windows.blyx", b"0\n4\n8\n12\n9223372036854775807\n"),
            ("control", "tests/direct/range-control.blyx", b"lower\nupper\n1\n-2\n35\n5\n10\n"),
        ]:
            stdout, _ = execute(name, (ROOT / path).read_bytes())
            assert stdout == expected, (name, stdout)

        rng = random.Random(1204)
        pairs = [(MIN, MIN), (MIN, MIN + 2), (MAX - 2, MAX), (MAX, MAX),
                 (MAX, MIN), (0, MIN), (-2, 2), (2, -2)]
        pairs.extend((rng.randint(-12, 12), rng.randint(-12, 12)) for _ in range(48))
        source, lines = ["fn main() {"], []
        for low, high in pairs:
            for inclusive, token in ((False, ".."), (True, "..=")):
                source.append(f'for i in {low}{token}{high} {{ println!(i); }} println!("end");')
                lines.extend(str(value) for value in range(low, high + inclusive))
                lines.append("end")
        source.append("}")
        stdout, _ = execute("intervals", "\n".join(source).encode())
        assert stdout.decode().splitlines() == lines

        cases = [
            ('for x in true..2 {}', "range start must be an integer"),
            ('for x in 0..="hi" {}', "range end must be an integer"),
            ("for x in 0..2 { x = 9; }", "immutable binding"),
            ("for x in 0..2 { break 4; }", "type mismatch"),
            ("for x in 0..2 {} println!(x);", "unknown binding"),
            ("for x in 0..2 {} continue;", "continue outside loop"),
            ("for x in 0 3 {}", "expected .."),
            ("for x in 0..= {}", "range end must be an integer"),
            ("for x in 0..1..3 {}", "expected {"),
        ]
        for body, diagnostic in cases:
            result = subprocess.run([compiler, "check"], env=env, input=("fn main() { " + body + " }").encode(),
                                    capture_output=True, timeout=10)
            assert result.returncode == 1 and not result.stdout and diagnostic.encode() in result.stderr, (body, result)

        # In this one-function fixture each iteration of code generation can release its shadow.
        statements = b"{ let item = 9; total += item; }" * 512
        stdout, binary = execute("siblings", b"fn main(){ let mut total=0;" + statements + b"println!(total); }")
        assert stdout == b"4608\n"
        prologue = binary.rindex(FRAME)
        assert struct.unpack_from("<I", binary, prologue + len(FRAME))[0] == 16
        # Nested match expressions keep distinct simultaneous values inside the loop frame.
        stdout, _ = execute("nesting", b"""fn main(){
          let mut out=0;
          for i in 0..3 { let n=match i { 0=>{let tmp=4; tmp},_=>match i {1=>5,_=>6} };
            let inner=loop { break n+i; }; out+=inner; }
          println!(out); }""")
        assert stdout == b"18\n"
    print("PASS: 112 intervals, nine diagnostics, branch control, nested storage and a 16-byte sibling frame")


if __name__ == "__main__":
    main()
