# The self-hosted Blyx compiler

The x64 archives of the main Blyx 0.5.0 language release include a self-hosted compiler. It writes Windows PE and Linux ELF executables. Its scanner, parser, type checker, x86-64 code generator, executable writer and native runtime live in [compiler.blyx](compiler.blyx). One of the programs it compiles is the compiler itself.

## Build numerical programs with the language release

Extract the [Blyx 0.5.0 language archive](https://github.com/Rahulchaube1/blyxxxx/releases/tag/v0.5.0) for Windows x64 or Linux x64. Save [the nearest-centroid example](../../../examples/ml/nearest_centroid.blyx) as `centroid.blyx`.

```sh
./blyxc build centroid.blyx --backend selfhost -o centroid
./centroid
```

The program prints `5`, `25` and `true`. In PowerShell use `.\blyxc.exe`, give the output a `.exe` suffix and run `.\centroid.exe`. The same backend handles f64 vector reductions, elementwise arithmetic, checked vector access and `std::rt` deadlines.

The main command reports `blyxc 0.5.0`. The bundled `blyxc-selfhost` retains the component banner `blyxc direct 0.6.0` for compatibility. Identify the component build by the main release tag and SHA-256 digest. The x64 archives include its corresponding `share/blyx/compiler.blyx`. [Compiler measurements and release posters](https://www.blyx-lang.space/articles/native-vectors)

## Run the standalone Direct 0.6.0 examples

Extract the [archive for your OS](https://github.com/Rahulchaube1/blyxxxx/releases/tag/direct-v0.6.0). Compare the archive's SHA-256 digest with `SHA256SUMS` on the same release. The executable is called `blyxc` inside the archive. Run the commands in the extracted directory.

**Linux x64**

```sh
./blyxc --version
./blyxc check examples/reading-labels/main.blyx examples/reading-labels/labels.blyx
./blyxc build examples/reading-labels/main.blyx examples/reading-labels/labels.blyx -o readings
./readings
```

**Windows x64 · PowerShell**

```powershell
.\blyxc.exe --version
.\blyxc.exe check examples/reading-labels/main.blyx examples/reading-labels/labels.blyx
.\blyxc.exe build examples/reading-labels/main.blyx examples/reading-labels/labels.blyx -o readings.exe
.\readings.exe
```

The version is `blyxc direct 0.6.0`. The example prints two lines.

```text
Log the reading
Review the change
```

The entry file calls `label` in the second file. The compiler collects function signatures across the supplied files before checking their bodies. Reverse the two input paths and the output of the program is the same. Each file has its own end of input. Functions share a namespace and the project must define exactly one `fn main()`.

## Compiler commands

| Command | Behavior |
| --- | --- |
| `blyxc check FIRST.blyx [MORE.blyx ...]` | Checks names, function signatures, types and control flow. Success exits with status 0 and writes nothing. |
| `blyxc check` | Reads program text from standard input and performs the same checks. |
| `blyxc build FIRST.blyx [MORE.blyx ...] -o OUTPUT` | Checks the same program and creates a native executable. Choose a fresh path. An existing file is preserved. |
| `blyxc` with no arguments | Reads one source from standard input and writes executable bytes to standard output. Use binary-safe streams. |
| `blyxc --help` or `--version` | Prints the command syntax or compiler version. |

An error in a multi-file build identifies the input by its one-based position in the command, followed by the byte offset within that file and its one-based line and column. The byte offset starts at zero. A UTF-8 character counts as one column. LF, CRLF and CR line endings are supported.

## Choose a response with `match`

The status-policy example classifies a response code and checks the retry budget for a rate-limited request. The subject is evaluated once. The first matching arm supplies the value of the expression.

```blyx
fn response(status: i64, retries: i64) -> str {
    match status {
        200 => "accept",
        429 => match retries > 0 {
            true => "retry",
            false => "retry budget exhausted",
        },
        _ => "investigate",
    }
}
```

Patterns can be signed integer literals, UTF-8 string literals, booleans or the wildcard `_`. An integer or string match needs a final wildcard. A boolean match can cover both `true` and `false` explicitly. Arms that produce a value must agree on its type. A block can also return from the enclosing function or leave an enclosing loop.

Run `./blyxc build examples/status-policy.blyx -o policy` followed by `./policy` on Linux. In PowerShell, run `.\blyxc.exe build examples/status-policy.blyx -o policy.exe` followed by `.\policy.exe`. The example prints four lines.

```text
accept
retry
investigate
retry budget exhausted
```

## Standalone Direct 0.6.0 language coverage

The packed-reading example stores a readiness flag, channel and measurement in one integer. Run `./blyxc build examples/packed-reading.blyx -o packed` and then `./packed` on Linux. On Windows use `.\blyxc.exe build examples/packed-reading.blyx -o packed.exe` and `.\packed.exe`. It reports channel 10 and reading 300, then toggles the readiness bit. [Source](https://github.com/Blyx-lang-space/blyx-direct/blob/v0.6.0/examples/packed-reading.blyx)

| Area | Supported in this release |
| --- | --- |
| Values | Checked signed 64-bit integers, booleans and UTF-8 strings (`String` or `str`). String equality compares the complete byte content, including embedded NULs. A function with no result can use an explicit `unit` return type. |
| Functions | Definitions across explicitly supplied source files, forward calls, recursion, up to eight parameters, explicit returns and tail expressions. |
| Control flow | Block scope, mutable bindings, arithmetic and comparisons, short-circuit logic, conditions, signed integer `for` ranges, `while`, `loop`, `break` and `continue`. |
| Text | Line comments, nested block comments, ordinary UTF-8 and escapes including `\0` and `\u{1f426}`. Unicode escapes accept 1–6 hex digits denoting a Unicode scalar. |
| Native services | `print!` and `println!` write output. A source file that imports `std::bootstrap` also has the bounded workspace and byte-stream operations used by the compiler. |
| Bounds | Up to 128 explicitly supplied source files, 256 KiB of combined source text, 1,024 function definitions and 1 MiB of generated instructions. |
| Platforms | Windows x86-64 and Linux x86-64. The browser playground and the numerical toolchain have their own runtime and feature coverage. |

## Optimized integer branches and output

Build `examples/branch-count.blyx` to count eight sample delays across three intervals. Run `./blyxc build examples/branch-count.blyx -o counts` and then `./counts` on Linux. On Windows, use `.\blyxc.exe build examples/branch-count.blyx -o counts.exe` and `.\counts.exe`. The counts are 3, 3 and 2.

Direct emits shorter x86-64 instructions when an integer operand is an immediate or a local variable. A comparison feeding an `if` or `while` can branch on the processor flags directly. A comparison used as a value still produces a Blyx boolean. Signed overflow, division by zero and invalid shift counts still exit with status 4.

When a bootstrap program opens a fresh output file with `boot_output`, the runtime collects up to 4,096 bytes per write. Output already written survives a checked trap, and switching files drains the old file first. Individual `boot_write` calls on inherited streams remain visible immediately. The differential suite checks 550 numerical and branch results, 11 trap cases and five stream scenarios on each operating system.

## Iterating over signed integer ranges

```blyx
fn main() {
    for offset in 0..4 {
        println!(offset);
    }
    for mark in 9223372036854775806..=9223372036854775807 {
        println!(mark);
    }
}
```

`start..end` excludes the end. `start..=end` includes it. Both evaluate the start and then the end once, before introducing the read-only loop variable. A reversed interval is empty. An inclusive interval ending at the largest signed integer terminates after printing that value. Use `break` to leave the nearest loop and `continue` to advance it.

The range-windows example finds the starting rows of complete four-row windows in a 16-row dataset with a stride of four. Run `./blyxc build examples/range-windows.blyx -o windows` and then `./windows` on Linux. On Windows, run `.\blyxc.exe build examples/range-windows.blyx -o windows.exe` and then `.\windows.exe`. It prints 0, 4, 8 and 12, followed by the largest signed endpoint.

The compiler reuses space in a function's stack frame as each block goes out of scope. Temporary values from two sequential blocks can occupy the same slot. Nested blocks keep their simultaneously live values in separate slots.

## Integer literals and arithmetic

Use `0b`, `0o` and `0x` for binary, octal and hexadecimal integer literals. Uppercase prefixes, underscore grouping and an `i64` suffix are accepted. The signed range is −2⁶³ through 2⁶³−1. A literal outside that range reports its first overflowing digit.

Bitwise operators on integers are `&` (AND), `|` (OR), `^` (XOR), `<<` (left shift) and `>>` (arithmetic right shift). A left shift discards high bits. A right shift extends the sign. Shift counts are integers from 0 through 63. Arithmetic binds more tightly than shifts, followed by bitwise AND, XOR, OR and comparisons.

Checked integer overflow, integer division by zero, shift counts outside the supported range and invalid bootstrap memory accesses terminate the generated program with status 4. The standalone Direct 0.6.0 archive covers scalar programs. The main language 0.5.0 archive adds self-hosted floating-point arithmetic, numerical vectors and native timers. Package imports use the main language driver's rustc backend.

## Rebuild the executable from Blyx

In the extracted directory on Linux, run the following commands.

```sh
./blyxc build compiler.blyx -o generation2
./generation2 build compiler.blyx -o generation3
cmp blyxc generation2 && cmp generation2 generation3
```

In PowerShell on Windows, run the following commands and compare the three digests.

```powershell
.\blyxc.exe build compiler.blyx -o generation2.exe
.\generation2.exe build compiler.blyx -o generation3.exe
Get-FileHash .\blyxc.exe, .\generation2.exe, .\generation3.exe
```

The release workflow starts with the published Direct 0.5.0 executable for the target OS and verifies its archive against a pinned SHA-256 digest. That seed compiles the new source. The resulting compiler compiles the same source twice in succession. The last two executables must match byte for byte before the tests and packaging complete. Rust was used for the historical first seed. Direct 0.6.0 builds from the previous released Blyx executable.

To rerun the release check from a checkout, pass the previous official executable to `python tools/test-self-host.py /absolute/path/to/seed`. Python launches the processes and checks their outputs. The compiler and the programs it builds run with an empty `PATH`.

The earlier 0.2.0 Linux release also rebuilt inside an offline filesystem containing only the 0.1.0 executable, the 0.2.0 Blyx source and an empty scratch directory. Each new compiler ran as an unprivileged user. The second and third generations were identical to its public Linux download. [Reproduction commands](https://github.com/Rahulchaube1/blyxxxx/blob/0355f00917f9f2732aa0cf87ce7c76cc729e8b36/tools/verify-direct-empty-root.py) · [File inventory, process outputs and hashes](https://www.blyx-lang.space/articles/direct-compiler-02/empty-root.json)

[Native builds handbook](https://doc.blyx-lang.space/guide/native-builds) · [Engineering article](https://www.blyx-lang.space/articles/direct-compiler-02)
