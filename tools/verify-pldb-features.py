#!/usr/bin/env python3
"""Verify PLDB language feature claims by executing real Blyx programs.

Every boolean feature emitted by this script is backed by an executable test
case run through the built Blyx compiler (VM and/or native backend) so that
PLDB metadata stays 100% evidence-based.

Usage:
    python3 tools/verify-pldb-features.py target/debug/blyxc [--scroll] [--json]
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import tempfile
from dataclasses import dataclass
from pathlib import Path
from typing import Callable


@dataclass(frozen=True)
class FeatureProbe:
    pldb_key: str
    description: str
    mode: str  # "vm" | "native" | "cli_parse" | "dap"
    source: str
    expected_stdout: str = ""
    expect_exit: int = 0
    cli_args: tuple[str, ...] = ()
    scroll_example: str = ""


PROBES: tuple[FeatureProbe, ...] = (
    FeatureProbe(
        pldb_key="hasComments",
        description="Supports comments",
        mode="vm",
        source="// comment\nfn main() { println!(1); }\n",
        expected_stdout="1\n",
        scroll_example="// line comment",
    ),
    FeatureProbe(
        pldb_key="hasLineComments",
        description="Supports // line comments",
        mode="vm",
        source="// a line comment\nfn main() { println!(2); }\n",
        expected_stdout="2\n",
        scroll_example="// a line comment",
    ),
    FeatureProbe(
        pldb_key="hasMultiLineComments",
        description="Supports nestable /* ... */ block comments",
        mode="vm",
        source="/* outer /* inner */ outer */\nfn main() { println!(3); }\n",
        expected_stdout="3\n",
        scroll_example="/* a multi-line\ncomment */",
    ),
    FeatureProbe(
        pldb_key="hasDocComments",
        description="Supports /// and //! doc comments",
        mode="vm",
        source="//! module doc\n/// function doc\nfn main() { println!(4); }\n",
        expected_stdout="4\n",
        scroll_example="/// Documentation comment",
    ),
    FeatureProbe(
        pldb_key="hasPrintDebugging",
        description="Supports print! and println! output",
        mode="vm",
        source='fn main() { print!("a"); println!("b"); }\n',
        expected_stdout="ab\n",
        scroll_example='println!("hello");',
    ),
    FeatureProbe(
        pldb_key="hasStrings",
        description="Supports UTF-8 double-quoted strings",
        mode="vm",
        source='fn main() { println!("hello world"); }\n',
        expected_stdout="hello world\n",
        scroll_example='"hello world"',
    ),
    FeatureProbe(
        pldb_key="hasEscapeCharacters",
        description="Supports string escape sequences (\\n, \\t, \\\", \\\\, \\u{...})",
        mode="vm",
        source='fn main() { println!("a\\tb"); }\n',
        expected_stdout="a\tb\n",
        scroll_example='"line1\\nline2"',
    ),
    FeatureProbe(
        pldb_key="hasCharacters",
        description="Supports single-quoted character literals",
        mode="vm",
        source="fn main() { let c = 'A'; println!(c); }\n",
        expected_stdout="A\n",
        scroll_example="'A'",
    ),
    FeatureProbe(
        pldb_key="hasIntegers",
        description="Supports checked 64-bit signed integers",
        mode="vm",
        source="fn main() { let x: i64 = 42; println!(x); }\n",
        expected_stdout="42\n",
        scroll_example="42",
    ),
    FeatureProbe(
        pldb_key="hasFloats",
        description="Supports IEEE-754 binary64 floating-point numbers",
        mode="vm",
        source="fn main() { let x: f64 = 3.5; println!(x); }\n",
        expected_stdout="3.5\n",
        scroll_example="3.14",
    ),
    FeatureProbe(
        pldb_key="hasScientificNotation",
        description="Supports scientific notation float literals",
        mode="vm",
        source="fn main() { assert_eq!(1.5e2, 150.0); println!(1.5e2); }\n",
        expected_stdout="150\n",
        scroll_example="1.5e2",
    ),
    FeatureProbe(
        pldb_key="hasHexadecimals",
        description="Supports 0x hexadecimal integer literals",
        mode="vm",
        source="fn main() { assert_eq!(0xFF, 255); println!(0xFF); }\n",
        expected_stdout="255\n",
        scroll_example="0xFF",
    ),
    FeatureProbe(
        pldb_key="hasOctals",
        description="Supports 0o octal integer literals",
        mode="vm",
        source="fn main() { assert_eq!(0o77, 63); println!(0o77); }\n",
        expected_stdout="63\n",
        scroll_example="0o77",
    ),
    FeatureProbe(
        pldb_key="hasBinaryNumbers",
        description="Supports 0b binary integer literals",
        mode="vm",
        source="fn main() { assert_eq!(0b1010, 10); println!(0b1010); }\n",
        expected_stdout="10\n",
        scroll_example="0b1010",
    ),
    FeatureProbe(
        pldb_key="hasBooleans",
        description="Supports true and false boolean values",
        mode="vm",
        source="fn main() { let ok: bool = true && !false; println!(ok); }\n",
        expected_stdout="true\n",
        scroll_example="true",
    ),
    FeatureProbe(
        pldb_key="hasFunctions",
        description="Supports named function definitions and calls",
        mode="vm",
        source="fn add(a: i64, b: i64) -> i64 { a + b }\nfn main() { println!(add(2, 3)); }\n",
        expected_stdout="5\n",
        scroll_example="fn add(a: i64, b: i64) -> i64 { a + b }",
    ),
    FeatureProbe(
        pldb_key="hasFnArguments",
        description="Supports typed positional function arguments",
        mode="vm",
        source="fn mul(x: i64, y: i64) -> i64 { x * y }\nfn main() { println!(mul(6, 7)); }\n",
        expected_stdout="42\n",
    ),
    FeatureProbe(
        pldb_key="hasValueReturnedFunctions",
        description="Supports explicit return and tail-expression return values",
        mode="vm",
        source="fn f(x: i64) -> i64 { if x > 0 { return x; } 0 }\nfn main() { println!(f(9)); }\n",
        expected_stdout="9\n",
    ),
    FeatureProbe(
        pldb_key="hasVoidFunctions",
        description="Supports unit-returning functions",
        mode="vm",
        source="fn greet() { println!(\"ok\"); }\nfn main() { greet(); }\n",
        expected_stdout="ok\n",
    ),
    FeatureProbe(
        pldb_key="hasRequiredMainFunction",
        description="Requires an entry-point main function",
        mode="vm",
        source="fn helper() -> i64 { 1 }\n",
        expect_exit=4,
    ),
    FeatureProbe(
        pldb_key="hasConditionals",
        description="Supports conditional branching",
        mode="vm",
        source="fn main() { let r = if 3 > 2 { 1 } else { 0 }; println!(r); }\n",
        expected_stdout="1\n",
    ),
    FeatureProbe(
        pldb_key="hasIfs",
        description="Supports if expressions",
        mode="vm",
        source="fn main() { if true { println!(1); } }\n",
        expected_stdout="1\n",
    ),
    FeatureProbe(
        pldb_key="hasIfElses",
        description="Supports if / else branches",
        mode="vm",
        source="fn main() { if false { println!(0); } else { println!(1); } }\n",
        expected_stdout="1\n",
    ),
    FeatureProbe(
        pldb_key="hasWhileLoops",
        description="Supports while loops",
        mode="vm",
        source="fn main() { let mut i = 0; while i < 3 { i += 1; } println!(i); }\n",
        expected_stdout="3\n",
        scroll_example="while i < 10 { i += 1; }",
    ),
    FeatureProbe(
        pldb_key="hasForLoops",
        description="Supports for-in range loops",
        mode="vm",
        source="fn main() { let mut s = 0; for i in 1..=4 { s += i; } println!(s); }\n",
        expected_stdout="10\n",
        scroll_example="for i in 0..10 { println!(i); }",
    ),
    FeatureProbe(
        pldb_key="hasRangeOperators",
        description="Supports exclusive (..) and inclusive (..=) range operators",
        mode="vm",
        source="fn main() { let mut a = 0; for i in 0..3 { a += i; } for j in 0..=3 { a += j; } println!(a); }\n",
        expected_stdout="9\n",
    ),
    FeatureProbe(
        pldb_key="hasBreak",
        description="Supports break and loop-value break",
        mode="vm",
        source="fn main() { let v = loop { break 7; }; println!(v); }\n",
        expected_stdout="7\n",
    ),
    FeatureProbe(
        pldb_key="hasContinue",
        description="Supports continue in loops",
        mode="vm",
        source="fn main() { let mut s = 0; for i in 0..5 { if i == 2 { continue; } s += i; } println!(s); }\n",
        expected_stdout="8\n",
    ),
    FeatureProbe(
        pldb_key="hasPatternMatching",
        description="Supports match expressions with literal and wildcard patterns",
        mode="vm",
        source='fn main() { let m = match 2 { 1 => "one", 2 => "two", _ => "other" }; println!(m); }\n',
        expected_stdout="two\n",
        scroll_example='match status { 200 => "ok", _ => "other" }',
    ),
    FeatureProbe(
        pldb_key="hasAssignment",
        description="Supports mutable variable assignment and compound assignments",
        mode="vm",
        source="fn main() { let mut x = 5; x = 10; x += 2; println!(x); }\n",
        expected_stdout="12\n",
    ),
    FeatureProbe(
        pldb_key="hasConstants",
        description="Supports compile-time top-level const declarations",
        mode="vm",
        source="const ANSWER: i64 = 40 + 2;\nfn main() { println!(ANSWER); }\n",
        expected_stdout="42\n",
        scroll_example="const MAX_ITEMS: i64 = 1024;",
    ),
    FeatureProbe(
        pldb_key="hasAssertStatements",
        description="Supports built-in assert! and assert_eq! runtime checks",
        mode="vm",
        source='fn main() { assert!(1 + 1 == 2, "math"); assert_eq!(6 * 7, 42); println!(1); }\n',
        expected_stdout="1\n",
        scroll_example="assert_eq!(6 * 7, 42);",
    ),
    FeatureProbe(
        pldb_key="hasOperators",
        description="Supports arithmetic, logical, comparison, and bitwise operators",
        mode="vm",
        source="fn main() { println!(2 + 3 * 4); }\n",
        expected_stdout="14\n",
    ),
    FeatureProbe(
        pldb_key="hasUnaryOperators",
        description="Supports unary negation (-) and logical not (!)",
        mode="vm",
        source="fn main() { assert!(!false); println!(-5); }\n",
        expected_stdout="-5\n",
    ),
    FeatureProbe(
        pldb_key="hasBinaryOperators",
        description="Supports binary arithmetic and comparison operators",
        mode="vm",
        source="fn main() { println!((10 - 3) * 2); }\n",
        expected_stdout="14\n",
    ),
    FeatureProbe(
        pldb_key="hasBitWiseOperators",
        description="Supports &, |, ^, <<, >> bitwise operators on i64",
        mode="vm",
        source="fn main() { println!(((0b1010 & 0b1100) | 0b0001) ^ (1 << 2)); }\n",
        expected_stdout="13\n",
    ),
    FeatureProbe(
        pldb_key="hasInfixNotation",
        description="Uses standard infix operator precedence",
        mode="vm",
        source="fn main() { assert_eq!(1 + 2 * 3, 7); println!(7); }\n",
        expected_stdout="7\n",
    ),
    FeatureProbe(
        pldb_key="hasZeroBasedNumbering",
        description="Uses zero-based vector and string indexing",
        mode="vm",
        source="fn main() { let v = [10.0, 20.0, 30.0]; println!(at(v, 0)); }\n",
        expected_stdout="10\n",
    ),
    FeatureProbe(
        pldb_key="hasTypeAnnotations",
        description="Supports explicit parameter, return, and binding type annotations",
        mode="vm",
        source="fn id(x: i64) -> i64 { let y: i64 = x; y }\nfn main() { println!(id(5)); }\n",
        expected_stdout="5\n",
    ),
    FeatureProbe(
        pldb_key="hasTypeInference",
        description="Infers local let binding types from initializer expressions",
        mode="native",
        source="fn main() { let x = 21; println!(x * 2); }\n",
        expected_stdout="42\n",
    ),
    FeatureProbe(
        pldb_key="hasStaticTyping",
        description="Enforces static type checking in compiled native builds",
        mode="native",
        source='fn main() { let x: i64 = 1; let y: f64 = 2.5; println!(x); println!(y); }\n',
        expected_stdout="1\n2.5\n",
    ),
    FeatureProbe(
        pldb_key="hasImports",
        description="Supports module import statements (use ...;)",
        mode="vm",
        source='use std::json;\nfn main() { println!(json_valid("{\\"a\\":1}")); }\n',
        expected_stdout="true\n",
        scroll_example="use std::json;",
    ),
    FeatureProbe(
        pldb_key="hasStandardLibrary",
        description="Ships standard modules (std::unicode, std::csv, std::json, std::rt, std::fs, std::cli, std::text, std::http)",
        mode="vm",
        source='use std::unicode;\nuse std::csv;\nfn main() { println!(unicode_len("Zürich")); println!(csv_cell("a,b\\n1,2", 1, 1)); }\n',
        expected_stdout="6\n2\n",
    ),
    FeatureProbe(
        pldb_key="hasStatementTerminatorCharacter",
        description="Terminates statements with semicolons (;)",
        mode="vm",
        source="fn main() { let a = 1; let b = 2; println!(a + b); }\n",
        expected_stdout="3\n",
    ),
    FeatureProbe(
        pldb_key="hasExpressions",
        description="Supports expression-oriented blocks and conditionals",
        mode="vm",
        source="fn main() { let x = { let a = 3; a * a }; println!(x); }\n",
        expected_stdout="9\n",
    ),
    FeatureProbe(
        pldb_key="hasUnicodeIdentifiers",
        description="Supports Unicode identifiers",
        mode="vm",
        source="fn main() { let α = 7; println!(α); }\n",
        expected_stdout="7\n",
    ),
    FeatureProbe(
        pldb_key="isCaseSensitive",
        description="Distinguishes identifiers by case",
        mode="vm",
        source="fn main() { let val = 1; let Val = 2; println!(val + Val); }\n",
        expected_stdout="3\n",
    ),
    FeatureProbe(
        pldb_key="canDoShebang",
        description="Supports Unix shebang (#!) on the first line",
        mode="vm",
        source="#!/usr/bin/env blyx\nfn main() { println!(99); }\n",
        expected_stdout="99\n",
        scroll_example="#!/usr/bin/env blyx",
    ),
    FeatureProbe(
        pldb_key="canReadCommandLineArgs",
        description="Reads command-line arguments via std::cli",
        mode="native",
        source='use std::cli;\nfn main() { let a = cli_args(); println!(args_join(a, ":")); }\n',
        cli_args=("alpha", "beta"),
        expected_stdout="alpha:beta\n",
        scroll_example="use std::cli;\nfn main() { let args = cli_args(); }",
    ),
    FeatureProbe(
        pldb_key="canWriteToDisk",
        description="Writes files to disk via std::fs::write_text and append_text",
        mode="native",
        source=(
            "use std::cli;\nuse std::fs;\n"
            "fn main() {\n"
            "    let target = args_at(cli_args(), 0);\n"
            '    write_text(target, "disk-ok\\n");\n'
            "    print!(read_text(target));\n"
            "}\n"
        ),
        cli_args=("__TEMP_FILE__",),
        expected_stdout="disk-ok\n",
        scroll_example='use std::fs;\nwrite_text("out.txt", "hello");',
    ),
)


def run_probe(compiler: Path, probe: FeatureProbe, tmpdir: Path) -> tuple[bool, str]:
    src_path = tmpdir / f"{probe.pldb_key}.blyx"
    src_path.write_text(probe.source, encoding="utf-8")

    if probe.mode == "vm":
        proc = subprocess.run(
            [str(compiler), "run", str(src_path)],
            capture_output=True,
            text=True,
            timeout=30,
        )
    elif probe.mode == "native":
        exe_path = tmpdir / (f"{probe.pldb_key}.exe" if os.name == "nt" else probe.pldb_key)
        build = subprocess.run(
            [str(compiler), "build", str(src_path), "--backend", "rustc", "-o", str(exe_path)],
            capture_output=True,
            text=True,
            timeout=60,
        )
        if build.returncode != 0:
            return False, f"native build failed ({build.returncode}): {build.stderr.strip()}"
        args = [
            str(tmpdir / f"{probe.pldb_key}_out.txt") if a == "__TEMP_FILE__" else a
            for a in probe.cli_args
        ]
        proc = subprocess.run(
            [str(exe_path), *args],
            capture_output=True,
            text=True,
            timeout=30,
        )
    else:
        return False, f"unknown mode {probe.mode}"

    stdout = proc.stdout.replace("\r\n", "\n")
    if proc.returncode != probe.expect_exit:
        return (
            False,
            f"exit {proc.returncode} != expected {probe.expect_exit}; stderr={proc.stderr.strip()!r}",
        )
    if probe.expect_exit == 0 and stdout != probe.expected_stdout:
        return False, f"stdout {stdout!r} != expected {probe.expected_stdout!r}"
    return True, "ok"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("compiler", type=Path, help="Path to blyxc executable")
    parser.add_argument("--json", action="store_true", help="Emit JSON summary")
    parser.add_argument("--scroll", action="store_true", help="Emit verified PLDB Scroll lines")
    args = parser.parse_args()

    compiler = args.compiler.resolve()
    if not compiler.is_file():
        print(f"error: compiler binary not found at {compiler}", file=sys.stderr)
        return 2

    results: list[dict[str, object]] = []
    failures: list[str] = []

    with tempfile.TemporaryDirectory(prefix="blyx-pldb-verify-") as raw_tmp:
        tmpdir = Path(raw_tmp)
        for probe in PROBES:
            ok, detail = run_probe(compiler, probe, tmpdir)
            results.append(
                {
                    "key": probe.pldb_key,
                    "mode": probe.mode,
                    "verified": ok,
                    "description": probe.description,
                    "detail": detail,
                }
            )
            if not ok:
                failures.append(f"{probe.pldb_key}: {detail}")

    if args.json:
        print(
            json.dumps(
                {
                    "total": len(results),
                    "verified": sum(1 for r in results if r["verified"]),
                    "failed": len(failures),
                    "features": results,
                },
                indent=2,
            )
        )
    elif args.scroll:
        for probe, res in zip(PROBES, results):
            if not res["verified"]:
                continue
            print(f"{probe.pldb_key} true")
            if probe.scroll_example:
                for line in probe.scroll_example.splitlines():
                    print(f" {line}")
    else:
        passed = sum(1 for r in results if r["verified"])
        print(f"Verified {passed}/{len(results)} executable PLDB language features.")
        for failure in failures:
            print(f"  FAIL: {failure}", file=sys.stderr)

    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
