"""Compare optimized operands, checked errors and native stream ordering with the last release."""

from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import argparse
import operator
import os
import subprocess
import tempfile


def checked_program():
    ops = {
        "+": operator.add, "-": operator.sub, "*": operator.mul,
        "|": operator.or_, "^": operator.xor, "&": operator.and_,
        "==": operator.eq, "!=": operator.ne, "<": operator.lt,
        ">": operator.gt, "<=": operator.le, ">=": operator.ge,
    }
    source = ["fn operand() -> i64 { 11 }", "fn main() {", "let left = 7;"]
    expected = []

    def check(code, answer):
        source.append(f"println!({code});")
        expected.append(str(answer).lower())

    for value in (-129, -128, -1, 0, 1, 7, 127, 128, 255, 65536, 2147483647, 2147483648, 4294967295, 4294967296):
        source.extend(["{", f"let right = {value};"])
        for token, operation in ops.items():
            for rhs in (str(value), "right"):
                check(f"left {token} {rhs}", operation(7, value))
                if token in ("==", "!=", "<", ">", "<=", ">="):
                    check(f"if left {token} {rhs} {{ 31 }} else {{ 47 }}", 31 if operation(7, value) else 47)
        source.append("}")
    for shift in (0, 1, 31, 32, 62, 63):
        source.extend(["{", f"let right = {shift};"])
        for rhs in (str(shift), "right"):
            signed = (7 << shift) & (2**64 - 1)
            check(f"left << {rhs}", signed - 2**64 if signed >= 2**63 else signed)
            check(f"-400 >> {rhs}", -400 >> shift)
        source.append("}")
    for value in (-7, 2, 2147483648):
        source.extend(["{", f"let right = {value};"])
        quotient = (19 // abs(value)) * (-1 if value < 0 else 1)
        for rhs in (str(value), "right"):
            check(f"19 / {rhs}", quotient)
            check(f"19 % {rhs}", 19 - quotient * value)
        source.append("}")
    source.extend(["let operand=5;", "let yes=true;", 'let text = "x";', "let mut x=5;"])
    check("left + operand()", 18)
    check("left + operand * 3", 22)
    check("left + 2 * 3", 13)
    check("if yes == (left != operand) { 3 } else { 9 }", 3)
    check('text == "x" && ("y" != text || left > operand)', True)
    check("if (if yes { left == 8 } else { left == 7 }) { 0 } else { 1 }", 1)
    check("if false && 1 / 0 == 7 || yes { 4 } else { 8 }", 4)
    source.append("x += { x = 99; 2 };")
    check("x", 7)
    source.append("x -= 4294967296;")
    check("x", -4294967289)
    source.append("x += 4294967296; x += operand * 3;")
    check("x", 22)
    source.append("}")
    return "\n".join(source), ("\n".join(expected) + "\n").encode()


STREAMS = """use std::bootstrap;
fn main() {
    if boot_flag(0, "inherited") {
        boot_write(65); boot_err(66); boot_write(67); return;
    }
    if boot_flag(0, "live") { boot_write(65); loop {} }
    if !boot_output(1) { boot_exit(8); }
    if boot_flag(0, "trap") { boot_write(65); boot_get(-1); return; }
    if boot_flag(0, "invalid") { boot_write(65); boot_write(256); return; }
    for i in 0..4097 { boot_write(i & 255); }
    if boot_output(2) { boot_exit(9); }
    boot_write(66);
    if !boot_output(3) { boot_exit(10); }
    boot_write(67); boot_err(68); print!("E"); print!(42); print!(true); boot_write(70); boot_exit(3);
}
"""


def check_compiler(compiler, root):
    env = {**os.environ, "PATH": ""}
    suffix = ".exe" if os.name == "nt" else ""

    def build(name, source):
        path = root / (name + ".blyx")
        path.write_text(source, encoding="utf-8")
        exe = root / (name + suffix)
        compiled = subprocess.run([compiler, "build", path, "-o", exe], capture_output=True, env=env, timeout=45)
        assert compiled.returncode == 0, (name, compiled.stderr.decode(errors="replace"))
        exe.chmod(0o755)
        return exe

    def run(exe, *args):
        proc = subprocess.run([exe, *args], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, env=env, timeout=15)
        return proc.returncode, proc.stdout

    program, expected = checked_program()
    assert run(build("operands", program)) == (0, expected)
    for index, expression in enumerate(["9223372036854775807 + 1", "-9223372036854775808 - 1",
                                         "4294967296 * 4294967296", "-9223372036854775808 / -1",
                                         "7 / 0", "7 % 0", "7 << 64", "7 >> -1"]):
        assert run(build(f"overflow{index}", f"fn main() {{ println!({expression}); }}")) == (4, b""), expression
    for index, statement in enumerate(["x += 1", "x += 2147483648", "x += y"]):
        program = "fn main(){ let mut x=9223372036854775807; let y=2; " + statement + "; }"
        assert run(build(f"inplace{index}", program)) == (4, b""), statement
    exe = build("streams", STREAMS)
    assert run(exe, "inherited") == (0, b"ABC")
    with subprocess.Popen([exe, "live"], stdout=subprocess.PIPE, env=env) as proc:
        with ThreadPoolExecutor(max_workers=1) as worker:
            try:
                assert worker.submit(proc.stdout.read, 1).result(timeout=5) == b"A"
            finally:
                proc.kill()
                proc.wait()
    for case in ("trap", "invalid"):
        output = root / (case + ".bin")
        assert run(exe, case, output) == (4, b"")
        assert output.read_bytes() == b"A"
    first, occupied, second = (root / name for name in ["first.bin", "occupied.bin", "second.bin"])
    occupied.write_bytes(b"original")
    assert run(exe, "switch", first, occupied, second) == (3, b"D")
    assert first.read_bytes() == bytes(range(256)) * 16 + b"\x00B"
    assert second.read_bytes() == b"CE42trueF"
    assert occupied.read_bytes() == b"original"
    return len(expected.splitlines())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("compilers", type=Path, nargs="+", help="Candidate and optional released control compiler")
    for compiler in parser.parse_args().compilers:
        with tempfile.TemporaryDirectory() as directory:
            count = check_compiler(compiler.resolve(), Path(directory))
            print(f"{compiler.name}: {count} numerical or branch results, 11 traps and 5 output scenarios passed")
