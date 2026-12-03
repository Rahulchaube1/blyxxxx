"""Exercise Direct pattern dispatch, diagnostics, lexical scope and long jump fixups."""

import argparse
import os
from pathlib import Path
import subprocess
import tempfile


ROOT = Path(__file__).resolve().parents[1]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("compiler", type=Path)
    compiler = parser.parse_args().compiler.resolve()
    env = {**os.environ, "PATH": ""}
    suffix = ".exe" if os.name == "nt" else ""
    with tempfile.TemporaryDirectory() as temp:
        root = Path(temp)
        for name, source, expected in [
            ("policy", ROOT/"examples/direct/status-policy.blyx", b"accept\nretry\ninvestigate\nretry budget exhausted\n"),
            ("patterns", ROOT/"tests/direct/match-values.blyx", b"sampled\nlow\n1\ntrue\n7\n8\n11\n17\ndone\n"),
            ("bindings", ROOT/"tests/direct/binding-scopes.blyx", b"151\n153\n"),
        ]:
            exe = root/(name+suffix)
            subprocess.run([compiler,"build",source,"-o",exe],env=env,check=True,timeout=60)
            if os.name != "nt":
                exe.chmod(0o755)
            result = subprocess.run([exe],env=env,capture_output=True,timeout=15)
            assert (result.returncode,result.stdout,result.stderr) == (0,expected,b""), (name,result)

        cases = [
            ("match 1 { 2 => 1 }", "non-exhaustive match", "}"),
            ("match true { true => 1 }", "non-exhaustive match", "}"),
            ('match "a" { "a" => 1 }', "non-exhaustive match", "}"),
            ("match 1 { _ => 3, 2 => 4 }", "unreachable match arm", "2"),
            ("match true { true => 1, true => 2, false => 3 }", "duplicate boolean match pattern", "true => 2"),
            ("match 1 { true => 1, _ => 2 }", "match pattern type mismatch", "true"),
            ('match true { "yes" => 1, _ => 2 }', "match pattern type mismatch", '"yes"'),
            ('match 1 { 1 => 2, _ => "two" }', "match arm result type mismatch", '"two"'),
            ("match () { _ => 1 }", "unsupported match subject", "()"),
            ("match 2 { some_name => 1, _ => 2 }", "expected a literal or _", "some_name"),
            ("match 1 { 1 => 5 _ => 9 }", "expected comma", "_"),
            ("match 1 { 1 -> 5, _ => 9 }", "expected =>", "->"),
        ]
        for expr, message, offending in cases:
            prefix = "fn main(){\n  let x = "
            src = (prefix + expr + ";\n}\n").encode()
            result = subprocess.run([compiler,"check"],input=src,env=env,capture_output=True,timeout=15)
            where = len(prefix) + expr.index(offending)
            assert result.returncode == 1 and not result.stdout, (expr,result)
            assert message.encode() in result.stderr and f"source byte {where} ".encode() in result.stderr, (expr,result.stderr)

        # A beginner-sized scope and a hashed scope report the same unknown name at its spelling.
        for count in (2, 10, 96):
            locals_ = "".join(f"let key{i}={i};" for i in range(count))
            src = ("fn main(){"+locals_+"{let nested=99;}println!(nested);}").encode()
            result = subprocess.run([compiler,"check"],input=src,env=env,capture_output=True,timeout=15)
            assert result.returncode == 1 and f"unknown binding at source byte {src.rindex(b'nested')} ".encode() in result.stderr
        # The old auxiliary break table could only address the first 490,000 code bytes.
        source = root/"long.blyx"
        source.write_text("fn main(){if false {"+"println!(0+0);"*17000+"} let x=loop{break 7;};println!(x);}",encoding="ascii")
        binary = root/("long"+suffix)
        subprocess.run([compiler,"build",source,"-o",binary],env=env,check=True,timeout=90)
        assert binary.stat().st_size > 500_000
        if os.name != "nt":
            binary.chmod(0o755)
        assert subprocess.check_output([binary],env=env,timeout=15)==b"7\n"
    print("PASS: pattern dispatch, 12 diagnostic locations, lexical scope and late loop exits")


if __name__ == "__main__":
    main()
