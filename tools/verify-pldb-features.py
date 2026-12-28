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
    mode: str  # "vm" | "native" | "direct_debuginfo"
    source: str
    expected_value: bool = True
    expected_stdout: str = ""
    expect_exit: int = 0
    expect_nonzero: bool = False
    expected_stderr_substring: str = ""
    cli_args: tuple[str, ...] = ()
    extra_files: tuple[tuple[str, str], ...] = ()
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
        pldb_key="hasMultilineStrings",
        description="Supports multi-line double-quoted string literals",
        mode="vm",
        source='fn main() { let s = "line1\nline2"; println!(s); }\n',
        expected_stdout="line1\nline2\n",
        scroll_example='"line1\nline2"',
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
        source="fn main() { println!(1.5e2); }\n",
        expected_stdout="150\n",
        scroll_example="1.5e2",
    ),
    FeatureProbe(
        pldb_key="hasHexadecimals",
        description="Supports 0x hexadecimal integer literals",
        mode="vm",
        source="fn main() { println!(0xFF); }\n",
        expected_stdout="255\n",
        scroll_example="0xFF",
    ),
    FeatureProbe(
        pldb_key="hasOctals",
        description="Supports 0o octal integer literals",
        mode="vm",
        source="fn main() { println!(0o77); }\n",
        expected_stdout="63\n",
        scroll_example="0o77",
    ),
    FeatureProbe(
        pldb_key="hasBinaryNumbers",
        description="Supports 0b binary integer literals",
        mode="vm",
        source="fn main() { println!(0b1010); }\n",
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
        pldb_key="hasGlobalScope",
        description="Supports module-level global scope declarations (const, fn, type)",
        mode="vm",
        source="const BASE: i64 = 10;\nfn main() { println!(BASE); }\n",
        expected_stdout="10\n",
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
        source="fn main() { println!(!false); println!(-5); }\n",
        expected_stdout="true\n-5\n",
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
        source="fn main() { println!(1 + 2 * 3); }\n",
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
        pldb_key="hasLists",
        description="Supports ordered vector/list literals and indexed access",
        mode="vm",
        source="fn main() { let v = [10.0, 20.0, 30.0]; println!(at(v, 2)); }\n",
        expected_stdout="30\n",
        scroll_example="let v = [10.0, 20.0, 30.0];",
    ),
    FeatureProbe(
        pldb_key="hasBoundedCheckedArrays",
        description="Enforces runtime bounds checking on vector element access",
        mode="vm",
        source="fn main() { let v = [1.0, 2.0]; println!(at(v, 5)); }\n",
        expect_exit=4,
        expected_stderr_substring="out of bounds",
    ),
    FeatureProbe(
        pldb_key="hasSingleTypeArrays",
        description="Enforces homogeneous binary64 numeric elements in vector literals",
        mode="vm",
        source='fn main() { let v = [1.0, "two"]; println!(len(v)); }\n',
        expect_exit=4,
        expected_stderr_substring="expected a number",
    ),
    FeatureProbe(
        pldb_key="hasTypeAnnotations",
        description="Supports explicit parameter, return, and binding type annotations",
        mode="vm",
        source="fn id(x: i64) -> i64 { let y: i64 = x; y }\nfn main() { println!(id(5)); }\n",
        expected_stdout="5\n",
    ),
    FeatureProbe(
        pldb_key="hasTypeAliases",
        description="Supports top-level type alias declarations",
        mode="vm",
        source="type Count = i64;\nfn main() { let n: Count = 7; println!(n); }\n",
        expected_stdout="7\n",
        scroll_example="type Count = i64;",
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
        pldb_key="hasModules",
        description="Supports file-based module graphs imported with use",
        mode="vm",
        source="use math_util;\nfn main() { println!(triple(7)); }\n",
        extra_files=(("math_util.blyx", "pub fn triple(x: i64) -> i64 { x * 3 }\n"),),
        expected_stdout="21\n",
    ),
    FeatureProbe(
        pldb_key="hasExports",
        description="Uses explicit pub declarations to export module items",
        mode="vm",
        source="use export_mod;\nfn main() { println!(double(9)); }\n",
        extra_files=(("export_mod.blyx", "pub fn double(x: i64) -> i64 { x * 2 }\n"),),
        expected_stdout="18\n",
    ),
    FeatureProbe(
        pldb_key="hasAccessModifiers",
        description="Supports pub visibility modifiers on functions",
        mode="vm",
        source="pub fn answer() -> i64 { 42 }\nfn main() { println!(answer()); }\n",
        expected_stdout="42\n",
        scroll_example="pub fn answer() -> i64 { 42 }",
    ),
    FeatureProbe(
        pldb_key="hasStandardLibrary",
        description="Ships standard modules (std::unicode, std::csv, std::json, std::rt, std::fs, std::cli, std::text, std::http)",
        mode="vm",
        source='use std::unicode;\nuse std::csv;\nfn main() { println!(unicode_len("Zürich")); println!(csv_cell("a,b\\n1,2", 1, 1)); }\n',
        expected_stdout="6\n2\n",
    ),
    FeatureProbe(
        pldb_key="hasExplicitStandardLibrary",
        description="Requires explicit use std::...; imports to access standard library modules",
        mode="vm",
        source='fn main() { println!(json_valid("{}")); }\n',
        expect_exit=4,
        expected_stderr_substring="requires use std::json",
    ),
    FeatureProbe(
        pldb_key="hasStatements",
        description="Supports let, return, break, continue, and expression statements",
        mode="vm",
        source="fn main() { let x = 1; println!(x); }\n",
        expected_stdout="1\n",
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
        pldb_key="hasReservedWords",
        description="Reserves language keywords so they cannot be used as variable identifiers",
        mode="vm",
        source="fn main() { let while = 1; println!(while); }\n",
        expect_nonzero=True,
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
    FeatureProbe(
        pldb_key="supportsBreakpoints",
        description="Supports DAP breakpoints and DWARF-4 .debug_line native records (--debuginfo)",
        mode="direct_debuginfo",
        source="fn main() { println!(42); }\n",
        expected_stdout="42\n",
    ),
    # ---- Verified negative (false) language properties ----
    FeatureProbe(
        pldb_key="hasSemanticIndentation",
        description="Does not use indentation-significant blocks (brace-delimited)",
        mode="vm",
        source="fn main() {\nlet x = 1;\n    let y = 2;\nprintln!(x + y);\n}\n",
        expected_value=False,
        expected_stdout="3\n",
    ),
    FeatureProbe(
        pldb_key="hasSinglePassParser",
        description="Does not require define-before-use ordering for top-level functions",
        mode="vm",
        source="fn main() { println!(later()); }\nfn later() -> i64 { 42 }\n",
        expected_value=False,
        expected_stdout="42\n",
    ),
    FeatureProbe(
        pldb_key="hasBuiltInRegex",
        description="Does not include built-in regex literal syntax",
        mode="vm",
        source="fn main() { let r = /abc/; println!(1); }\n",
        expected_value=False,
        expect_nonzero=True,
    ),
    FeatureProbe(
        pldb_key="hasRegularExpressionsSyntaxSugar",
        description="Does not support /regex/ syntax sugar",
        mode="vm",
        source="fn main() { let r = /a+b/; println!(1); }\n",
        expected_value=False,
        expect_nonzero=True,
    ),
    FeatureProbe(
        pldb_key="hasHereDocs",
        description="Does not support heredoc string syntax",
        mode="vm",
        source="fn main() { let s = <<<EOF\nhi\nEOF;\nprintln!(s); }\n",
        expected_value=False,
        expect_nonzero=True,
    ),
    FeatureProbe(
        pldb_key="hasDynamicTyping",
        description="Rejects changing a variable's type across assignments",
        mode="vm",
        source='fn main() { let mut x = 1; x = "hi"; println!(x); }\n',
        expected_value=False,
        expect_exit=4,
        expected_stderr_substring="cannot change its value type",
    ),
    FeatureProbe(
        pldb_key="hasCaseInsensitiveIdentifiers",
        description="Rejects mismatched identifier casing",
        mode="vm",
        source="fn main() { let foo = 1; println!(FOO); }\n",
        expected_value=False,
        expect_exit=4,
    ),
    FeatureProbe(
        pldb_key="canUseQuestionMarksAsPartOfIdentifier",
        description="Rejects '?' inside identifier names",
        mode="vm",
        source="fn main() { let ok? = true; println!(ok?); }\n",
        expected_value=False,
        expect_nonzero=True,
    ),
    FeatureProbe(
        pldb_key="hasStringConcatOperator",
        description="Does not overload + for string concatenation",
        mode="vm",
        source='fn main() { println!("a" + "b"); }\n',
        expected_value=False,
        expect_exit=4,
        expected_stderr_substring="expected a number",
    ),
    FeatureProbe(
        pldb_key="hasGotos",
        description="Does not support goto jumps",
        mode="vm",
        source="fn main() { goto end; end: println!(1); }\n",
        expected_value=False,
        expect_nonzero=True,
    ),
    FeatureProbe(
        pldb_key="hasSwitch",
        description="Does not have a switch statement (uses match expressions)",
        mode="vm",
        source="fn main() { switch 1 { case 1: println!(1); } }\n",
        expected_value=False,
        expect_nonzero=True,
    ),
    FeatureProbe(
        pldb_key="hasClasses",
        description="Does not have class declarations",
        mode="vm",
        source="class Foo { x: i64 }\nfn main() { println!(1); }\n",
        expected_value=False,
        expect_nonzero=True,
    ),
    FeatureProbe(
        pldb_key="hasTryCatch",
        description="Does not support try/catch exception blocks",
        mode="vm",
        source="fn main() { try { println!(1); } catch (e) { println!(0); } }\n",
        expected_value=False,
        expect_nonzero=True,
    ),
    FeatureProbe(
        pldb_key="hasTernaryOperators",
        description="Does not support ?: ternary operator (uses if/else expressions)",
        mode="vm",
        source="fn main() { let x = true ? 1 : 2; println!(x); }\n",
        expected_value=False,
        expect_nonzero=True,
    ),
    FeatureProbe(
        pldb_key="hasIncrementAndDecrementOperators",
        description="Does not support ++ or -- operators",
        mode="vm",
        source="fn main() { let mut x = 1; x++; println!(x); }\n",
        expected_value=False,
        expect_nonzero=True,
    ),
    FeatureProbe(
        pldb_key="hasDefaultParameters",
        description="Does not support default parameter values",
        mode="vm",
        source="fn f(x: i64 = 1) -> i64 { x }\nfn main() { println!(f()); }\n",
        expected_value=False,
        expect_nonzero=True,
    ),
    FeatureProbe(
        pldb_key="hasNamedArguments",
        description="Does not support named call arguments",
        mode="vm",
        source="fn f(x: i64) -> i64 { x }\nfn main() { println!(f(x: 1)); }\n",
        expected_value=False,
        expect_nonzero=True,
    ),
    FeatureProbe(
        pldb_key="hasArraySlicingSyntax",
        description="Does not support slice index syntax v[a:b]",
        mode="vm",
        source="fn main() { let v = [1.0, 2.0, 3.0]; let s = v[0:2]; println!(len(s)); }\n",
        expected_value=False,
        expect_nonzero=True,
    ),
    FeatureProbe(
        pldb_key="hasPipes",
        description="Does not support pipe operator |>",
        mode="vm",
        source="fn inc(x: i64) -> i64 { x + 1 }\nfn main() { println!(1 |> inc); }\n",
        expected_value=False,
        expect_nonzero=True,
    ),
    FeatureProbe(
        pldb_key="hasDecorators",
        description="Does not support @decorator syntax",
        mode="vm",
        source="@dec\nfn main() { println!(1); }\n",
        expected_value=False,
        expect_nonzero=True,
    ),
    FeatureProbe(
        pldb_key="hasLabels",
        description="Does not support labeled loops or statement labels",
        mode="vm",
        source="fn main() { 'outer: loop { break 'outer; } println!(1); }\n",
        expected_value=False,
        expect_nonzero=True,
    ),
    FeatureProbe(
        pldb_key="hasFunctionOverloading",
        description="Rejects duplicate function definitions with the same name",
        mode="vm",
        source="fn f(x: i64) -> i64 { x }\nfn f(x: i64, y: i64) -> i64 { x + y }\nfn main() { println!(f(1)); }\n",
        expected_value=False,
        expect_nonzero=True,
        expected_stderr_substring="duplicate function",
    ),
    FeatureProbe(
        pldb_key="hasOperatorOverloading",
        description="Does not support user-defined operator overloading",
        mode="vm",
        source="fn operator+(a: i64, b: i64) -> i64 { a + b }\nfn main() { println!(1); }\n",
        expected_value=False,
        expect_nonzero=True,
    ),
    FeatureProbe(
        pldb_key="hasVariadicFunctions",
        description="Does not support variadic (...) function parameter lists",
        mode="vm",
        source="fn f(a: i64, ...) -> i64 { a }\nfn main() { println!(f(1, 2)); }\n",
        expected_value=False,
        expect_nonzero=True,
    ),
    FeatureProbe(
        pldb_key="hasForEachLoops",
        description="Does not support for-each collection iteration (uses range loops)",
        mode="vm",
        source="fn main() { let v = [1.0, 2.0]; for x in v { println!(x); } }\n",
        expected_value=False,
        expect_nonzero=True,
    ),
    FeatureProbe(
        pldb_key="hasDestructuring",
        description="Does not support tuple destructuring bindings",
        mode="vm",
        source="fn main() { let (a, b) = (1, 2); println!(a + b); }\n",
        expected_value=False,
        expect_nonzero=True,
    ),
    FeatureProbe(
        pldb_key="hasVariableSubstitutionSyntax",
        description="Does not use $ sigil variable substitution syntax",
        mode="vm",
        source="fn main() { let $x = 1; println!($x); }\n",
        expected_value=False,
        expect_nonzero=True,
    ),
    FeatureProbe(
        pldb_key="hasSExpressions",
        description="Does not use Lisp S-expression syntax",
        mode="vm",
        source="fn main() { println!((+ 1 2)); }\n",
        expected_value=False,
        expect_nonzero=True,
    ),
    FeatureProbe(
        pldb_key="hasPostfixNotation",
        description="Does not use postfix (RPN) operator notation",
        mode="vm",
        source="fn main() { println!(1 2 +); }\n",
        expected_value=False,
        expect_nonzero=True,
    ),
    FeatureProbe(
        pldb_key="hasNull",
        description="Does not support null literal expressions in v0.6.0",
        mode="vm",
        source="fn main() { let x = null; println!(1); }\n",
        expected_value=False,
        expect_nonzero=True,
    ),
    FeatureProbe(
        pldb_key="hasExplicitTypeCasting",
        description="Does not support 'as' cast expressions in v0.6.0",
        mode="vm",
        source="fn main() { let x: i64 = 5; let y = x as f64; println!(y); }\n",
        expected_value=False,
        expect_nonzero=True,
    ),
    FeatureProbe(
        pldb_key="hasAsyncAwait",
        description="Does not execute async/await expressions in v0.6.0",
        mode="vm",
        source="async fn f() -> i64 { 1 }\nfn main() { println!(await f()); }\n",
        expected_value=False,
        expect_nonzero=True,
    ),
    FeatureProbe(
        pldb_key="hasPointers",
        description="Does not expose raw memory addresses or pointer dereference in v0.6.0",
        mode="vm",
        source="fn main() { let x = 1; let p = &x; println!(*p); }\n",
        expected_value=False,
        expect_nonzero=True,
    ),
    FeatureProbe(
        pldb_key="hasAnonymousFunctions",
        description="Does not execute closure expressions in v0.6.0",
        mode="vm",
        source="fn main() { let f = |x| x + 1; println!(f(2)); }\n",
        expected_value=False,
        expect_nonzero=True,
    ),
)


def run_probe(compiler: Path, probe: FeatureProbe, tmpdir: Path) -> tuple[bool, str]:
    probe_dir = tmpdir / probe.pldb_key
    probe_dir.mkdir(parents=True, exist_ok=True)
    for rel_name, content in probe.extra_files:
        extra_path = probe_dir / rel_name
        extra_path.parent.mkdir(parents=True, exist_ok=True)
        extra_path.write_text(content, encoding="utf-8")

    src_path = probe_dir / f"{probe.pldb_key}.blyx"
    src_path.write_text(probe.source, encoding="utf-8")

    if probe.mode == "vm":
        proc = subprocess.run(
            [str(compiler), "run", str(src_path)],
            capture_output=True,
            text=True,
            timeout=30,
        )
    elif probe.mode == "native":
        exe_path = probe_dir / (f"{probe.pldb_key}.exe" if os.name == "nt" else probe.pldb_key)
        build = subprocess.run(
            [str(compiler), "build", str(src_path), "--backend", "rustc", "-o", str(exe_path)],
            capture_output=True,
            text=True,
            timeout=60,
        )
        if build.returncode != 0:
            return False, f"native build failed ({build.returncode}): {build.stderr.strip()}"
        args = [
            str(probe_dir / f"{probe.pldb_key}_out.txt") if a == "__TEMP_FILE__" else a
            for a in probe.cli_args
        ]
        proc = subprocess.run(
            [str(exe_path), *args],
            capture_output=True,
            text=True,
            timeout=30,
        )
    elif probe.mode == "direct_debuginfo":
        exe_path = probe_dir / probe.pldb_key
        build = subprocess.run(
            [str(compiler), "build", str(src_path), "--backend", "direct", "--debuginfo", "-o", str(exe_path)],
            capture_output=True,
            text=True,
            timeout=60,
        )
        if build.returncode != 0:
            return False, f"direct debuginfo build failed ({build.returncode}): {build.stderr.strip()}"
        elf_bytes = exe_path.read_bytes()
        if b".debug_line" not in elf_bytes:
            return False, "ELF binary missing .debug_line DWARF section"
        proc = subprocess.run(
            [str(exe_path)],
            capture_output=True,
            text=True,
            timeout=30,
        )
    else:
        return False, f"unknown mode {probe.mode}"

    stdout = proc.stdout.replace("\r\n", "\n")
    stderr = proc.stderr.replace("\r\n", "\n")
    if probe.expect_nonzero:
        if proc.returncode == 0:
            return False, f"expected nonzero exit but got 0; stdout={stdout!r}"
    elif proc.returncode != probe.expect_exit:
        return (
            False,
            f"exit {proc.returncode} != expected {probe.expect_exit}; stderr={stderr.strip()!r}",
        )
    if probe.expected_stderr_substring and probe.expected_stderr_substring not in stderr:
        return (
            False,
            f"stderr {stderr.strip()!r} missing expected {probe.expected_stderr_substring!r}",
        )
    if not probe.expect_nonzero and probe.expect_exit == 0 and stdout != probe.expected_stdout:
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
                    "value": probe.expected_value,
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
            val_str = "true" if probe.expected_value else "false"
            print(f"{probe.pldb_key} {val_str}")
            if probe.scroll_example:
                for line in probe.scroll_example.splitlines():
                    print(f" {line}")
    else:
        passed = sum(1 for r in results if r["verified"])
        true_count = sum(1 for r in results if r["verified"] and r["value"])
        false_count = sum(1 for r in results if r["verified"] and not r["value"])
        print(
            f"Verified {passed}/{len(results)} executable PLDB language features "
            f"({true_count} true, {false_count} false)."
        )
        for failure in failures:
            print(f"  FAIL: {failure}", file=sys.stderr)

    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
