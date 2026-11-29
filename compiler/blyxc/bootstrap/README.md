# Blyx Direct 0.2.0

Blyx Direct compiles a program to a Windows x64 PE executable or a Linux x64 ELF executable. The scanner, parser, type checker, x86-64 code generator, executable writer and native runtime live in [compiler.blyx](compiler.blyx). One of the programs it compiles is the compiler itself.

## Check and run the example

Extract the [archive for your OS](https://github.com/Rahulchaube1/blyxxxx/releases/tag/direct-v0.2.0). Compare the archive's SHA-256 digest with `SHA256SUMS` on the same release. The executable is called `blyxc` inside the archive. Run the commands in the extracted directory.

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

The version is `blyxc direct 0.2.0`. The example prints two lines.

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

## Language coverage

| Area | Supported in this release |
| --- | --- |
| Values | Checked signed 64-bit integers, booleans and UTF-8 strings (`String` or `str`). String equality compares the complete byte content, including embedded NULs. A function with no result can use an explicit `unit` return type. |
| Functions | Definitions across explicitly supplied source files, forward calls, recursion, up to eight parameters, explicit returns and tail expressions. |
| Control flow | Block scope, mutable bindings, arithmetic and comparisons, short-circuit logic, conditions, `while`, `loop`, `break` and `continue`. |
| Text | Line comments, nested block comments, ordinary UTF-8 and escapes including `\0` and `\u{1f426}`. Unicode escapes accept 1–6 hex digits denoting a Unicode scalar. |
| Native services | `print!` and `println!` write output. A source file that imports `std::bootstrap` also has the bounded workspace and byte-stream operations used by the compiler. |
| Bounds | Up to 128 explicitly supplied source files, 256 KiB of combined source text, 1,024 function definitions and 1 MiB of generated instructions. |
| Platforms | Windows x86-64 and Linux x86-64. The browser playground and the numerical toolchain have their own runtime and feature coverage. |

Arithmetic overflow, division by zero and invalid bootstrap memory accesses terminate the generated program with status 4. Floating-point arithmetic, numerical vectors, general package imports and GPU execution are outside Direct 0.2.0's language coverage.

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

The release workflow starts with the published Direct 0.1.0 executable for the target OS and verifies its archive against a pinned SHA-256 digest. That seed compiles the new source. The resulting compiler compiles the same source twice in succession. The last two executables must match byte for byte before the tests and packaging complete. Rust was used for the historical first seed. Building 0.2.0 from the published seed and rebuilding the downloaded compiler invoke Blyx alone.

To rerun the release check from a checkout, pass the previous official executable to `python tools/test-self-host.py /absolute/path/to/seed`. Python launches the processes and checks their outputs. The compiler and the programs it builds run with an empty `PATH`.

The Linux release also rebuilt inside an offline filesystem containing only the 0.1.0 executable, the 0.2.0 Blyx source and an empty scratch directory. Each new compiler ran as an unprivileged user. The second and third generations were identical to the public Linux download. [Reproduction commands](https://github.com/Rahulchaube1/blyxxxx/blob/blyx-main/tools/verify-direct-empty-root.py) · [File inventory, process outputs and hashes](https://www.blyx-lang.space/articles/direct-compiler-02/empty-root.json)

[Native builds handbook](https://doc.blyx-lang.space/guide/native-builds) · [Engineering article](https://www.blyx-lang.space/articles/direct-compiler-02)
