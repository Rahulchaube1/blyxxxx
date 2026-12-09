# Executable alpha subset

The Blyx 0.5.0 CLI runs single-file programs on a bytecode VM. On Windows and Linux x64, its self-hosted backend compiles supported numerical programs to native code using a compiler written in Blyx. The x64 release archives include that executable and its source. [Native build lesson](https://doc.blyx-lang.space/guide/native-builds) · [Worked example and measurements](https://www.blyx-lang.space/articles/native-vectors)

The VM translates the parsed file to bytecode with numbered local slots and executes it under an instruction budget. Native builds produce a standalone executable for the selected operating system and architecture.

## Try it

Install Rust 1.85 or newer (edition 2024), then run:

```sh
cargo test --locked --workspace
cargo run -p blyxc -- run examples/basic/fibonacci.blyx
cargo install --path compiler/blyxc
blyxc new hello
blyxc run hello/src/main.blyx
```

`run` requires a parameterless `main`. Functions support positional arguments and recursion. Local `let` bindings are scoped to their block; inner bindings can shadow outer bindings. Returns propagate out of nested expressions to the enclosing function. `&&` and `||` short-circuit and require booleans. Integer arithmetic uses checked signed 64-bit operations; overflow and division/remainder by zero report a runtime error (exit 4).

`println!(expression)` prints one evaluated value plus a newline. `print!(expression)` omits the newline. Both permit no arguments. Format strings and multiple arguments are not implemented; braces in strings are literal. Unicode strings and lexer-supported escapes are preserved.

## Mutation and control flow

```blyx
fn main() {
    let mut n = 0;
    let mut sum = 0;
    while n < 10 {
        n += 1;
        if n % 2 == 0 { continue; }
        sum += n;
    }
    println!(sum);
    let answer = loop { break 42; };
    println!(answer);
}
```

This prints `25` and `42`. Run `examples/basic/loops.blyx` for factorial and loop-result examples (outputs `Factorial(6):`, `720`, `10`).

`let` bindings are immutable. Use `let mut` for assignment. Supported assignment operators include `=`, `+=`, `-=`, `*=`, `/=`, `%=` and the integer operators `&=`, `|=`, `^=`, `<<=` and `>>=`. Assignments return unit, require a variable target and preserve its runtime value kind. Compound assignment reads the old value before evaluating the right operand. Inner bindings shadow outer ones. Parameters are immutable.

`while` requires a boolean condition and evaluates to unit. `loop` repeats until `break` or `return`. `break value` is supported only in `loop`; `continue` starts the next iteration of the nearest loop. A called function cannot break or continue its caller's loop.

A block/function's last expression supplies its value only without a semicolon: `{ 42 }` yields 42, while `{ 42; }` yields unit. Explicit return works with either style.

A signed range such as `for i in 2..5` visits 2, 3 and 4. Write `2..=5` to visit 5 as well. A start greater than the end gives zero iterations. Match arms accept negative integer patterns. [Run a classified-delay example](https://www.blyx-lang.space/play?example=branch-count)

## Execution limits

Execution defaults to a budget of 1,000,000 steps and at most 64 simultaneous function calls. The VM charges VM operations and additional work for vector operations. Exceeding either limit reports a runtime error (exit 4). Parsing happens before execution. Wall-clock duration depends on the host.

```sh
blyxc run examples/basic/loops.blyx --max-steps 2000000
```

The budget must be a positive u64 integer; malformed/unknown run arguments return exit 2. Signed integer literals must fit i64, including `-9223372036854775808`.

## Limits

The hosted `check` command performs syntax validation. The VM checks value kinds at runtime and runs functions from one parsed source buffer. Host filesystem and CLI imports use the native project path. BIR optimization, actor scheduling and tensor components are available for inspection in the source tree. General user-defined types and GPU execution remain outside the portable VM subset.

## Next release gates

1. Integrate name resolution and type checking so unsupported programs fail before execution.
2. Add source-located runtime errors, parser-depth limits and module loading.
3. Stabilize collections, file/console I/O, package manifests and installation tests.
4. Expand native build coverage and differential tests.

The release study records native build times, binary sizes, bytecode execution times and soft deadlines. [Methods, source and raw samples](https://www.blyx-lang.space/articles/execution-paths#reproduce)

## Numerical code, clocks and native builds

Decimal literals use f64. Vector literals store contiguous f64 values and share immutable storage across function calls. Integers in vectors convert to f64. The interpreter promotes mixed integer/float arithmetic to f64. Floating-point division follows IEEE 754. Use `len(v)`, `at(v, index)`, `sum(v)` and `dot(left, right)`. Dot requires equal lengths. Indices start at zero. Interpreter reductions spend one step per element.

`blyxc build path.blyx [-o executable] [--backend auto|direct|selfhost|rustc]` defaults to auto. Select `selfhost` on Windows or Linux x64 to use the compiler written in Blyx. It supports scalar control flow, floating-point calculations, numerical vectors and `std::rt` deadlines. On Linux x86-64, `direct` uses the hosted driver's x86-64 emitter. The `rustc` backend supports project imports and native Apple silicon macOS builds with an installed Rust compiler and linker. Native code uses explicit return types and matching scalar operand types. The resulting executable runs on a compatible machine independently of the compiler.

Import `std::rt` for `clock_ns()` (monotonic nanoseconds), `sleep_us(duration)` (microseconds) and `deadline_wait(target)` (an absolute reading on the same clock). A wait may return late under load. The browser VM suspends the worker program during a wait and resumes it with its locals and remaining execution budget.

The browser and desktop editor use the same interpreter compiled to WebAssembly. Their workers limit source to 256 KiB, output to 64 KiB and elapsed time to eight seconds.

### Rebuild the editor runtime

Run these commands from the repository root after changing the lexer, parser or interpreter. Commit the regenerated WebAssembly module with the source change. On Windows, use Copy-Item for the copy step.

```sh
rustup target add wasm32-unknown-unknown
cargo build --locked --release -p blyxc --lib --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/blyxc.wasm website/public/runtime/blyx.wasm
node editors/code/scripts/prepare.cjs
node tools/test-editor-runtime.mjs
```

## Native command-line programs

Build a trusted local program with `blyxc build main.blyx -o mytool`, or compile and execute it once with `blyxc native-run main.blyx -- "hello world"`. Programs importing the CLI or filesystem host modules use the rustc backend and host linker. An executable produced by `build` can be started directly.

```blyx
use std::cli;
fn main() {
    let args = cli_args();
    println!(args_join(args, ", "));
}
```

| Import | Operations |
| --- | --- |
| `std::cli` | `cli_args()` returns an `arglist` excluding the executable. Use `args_new()`, `args_len(xs)`, `args_at(xs, i)`, `args_item(xs, i)`, `args_tail(xs, start)`, `args_push(xs, text)`, `args_concat(xs, ys)`, and `args_join(xs, separator)`. |
| `std::cli` | `env_get(key, fallback)` reads a nonempty Unicode environment value. `exe_dir()` returns the executable directory. `stdout_terminal()`, `stderr_line(text)` and `process_exit(code)` provide terminal I/O and exit status. |
| `std::cli` | `process_run(program, xs, env)` launches an executable with inherited standard I/O and returns its status. `process_exec(program, xs, env)` replaces the process on Unix and exits with the child status on Windows. Supply alternating environment keys and values, or `args_new()` to inherit the environment. |
| `std::fs` | `path_join(base, path)`, `is_file(path)`, `is_dir(path)`, `read_text(path)`, `write_text(path, content)`, `append_text(path, content)`, `create_dir(path)`, and `remove_file(path)` handle native paths, directories, and UTF-8 text files. Filesystem errors terminate the program with status 4. |
| `std::text` | `text_concat(left, right)`, `text_starts(text, prefix)`, `text_ends(text, suffix)`, `text_before(text, separator)`, and `text_after(text, prefix)`. The last removes a matching prefix. |
| Core built-ins | Top-level scalar `const NAME: TYPE = EXPR;` declarations, leading Unix `#!` shebang lines (preserving `#![...]` attributes), `assert!(cond)` / `assert!(cond, message)`, and `assert_eq!(left, right)` work across the bytecode VM, WebAssembly runtime, direct x86-64 ELF backend, and native Rust backend. Failed assertions exit with status 4. |

Argument-list operations return independent values. Indexing starts at zero. An out-of-range index exits with status 4. Slicing at the end returns an empty list. Lists preserve OS argument boundaries and non-Unicode values during forwarding. Converting an argument to text replaces invalid Unicode with U+FFFD. Process startup failures print to stderr and return 1. On Unix a child terminated by a signal reports 128 plus the signal number.

In native builds, `use util;` imports the `pub fn` declarations from a sibling `util.blyx`. Use `use tools::formatting;` for `tools/formatting.blyx` relative to the importing file. Each file declares its own imports. Private helpers are scoped to their file. Cycles and name collisions are compile errors.

In 0.2.1, native programs can use `std::text` to read delimited numerical data. `text_lines(text)` handles LF and CRLF. `text_split(text, separator)` retains empty fields and requires a nonempty separator. Both return an `arglist` that works with `args_len` and `args_at` from `std::cli`. Use `text_trim` for whitespace, `text_is_number` to validate a finite decimal or exponent, and `text_number` to convert it to f64. Invalid conversions end the program with status 4. `int_text` formats an i64 for diagnostics.
