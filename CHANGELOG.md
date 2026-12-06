# Blyx Changelog

## Hosted CLI 0.6.0

- Create, run, test and document projects with the new `blyx` command. Resolve local numerical modules and installed Nest dependencies.
- Navigate source with the language server and debug single-file bytecode programs with a source-level debugger.
- Embed the VM through C ABI v1 and Python ctypes. Register numerical callbacks or use explicit vector reductions.
- Install signed archives on Windows x64, Linux x64/ARM64 and macOS Intel/Apple Silicon. Manage pinned toolchains and Nest with blyxup.

[Release files and signed provenance](https://github.com/Rahulchaube1/blyxxxx/releases/tag/v0.6.0) · [Supported project commands](docs/project-tools.md)

## Blyx Direct 0.4.0

- Use an exhaustive `match` expression for integers, booleans and UTF-8 strings. Direct evaluates the input once and checks every arm's result type.
- Local names in large functions use an index that preserves scope and shadowing. On the 384-field benchmark, median build time fell from 435.483 to 286.815 ms on Windows and from 256.397 to 83.246 ms on Linux under WSL2. On Windows the 768-rule benchmark took 5.1% longer. All four inputs produced the same executable bytes as 0.3.0 on each platform.
- Blyx Language 1.5.0 runs an installed framework editor's batch example and checks its output. The web playground can share an edited program by link. A recipient can inspect the source before running it.

[Direct 0.4.0 archives](https://github.com/Rahulchaube1/blyx-direct/releases/tag/v0.4.0) · [Worked example, measurements and framework changes](https://www.blyx-lang.space/articles/matching-status) · [Blyx Language 1.5.0](https://github.com/Rahulchaube1/blyxxxx/releases/tag/editor-v1.5.0)

## Blyx Direct 0.2.0

- Build and type-check explicitly supplied Blyx source files together. The checker reports each error's input number, byte offset, line and column and can also read from standard input.
- Compare UTF-8 strings by content, write Unicode scalar and NUL escapes, and nest block comments.
- Use a standalone scoped block before another statement and spell the string and unit types as `str` and `unit`.
- Function lookup uses a collision-checked name index. Common integer literals and stack accesses use shorter x86-64 encodings.
- Native bootstrap programs read input in blocks of 4 KiB. Switching files resets the buffer. Small programs that only print results allocate no input buffer.
- The native release builds from a checksum-pinned Blyx compiler on Windows x64 and Linux x64. The final two compiler generations must match byte for byte.

[Native compiler source and examples](compiler/blyxc/bootstrap/README.md) · [Release archives](https://github.com/Rahulchaube1/blyxxxx/releases/tag/direct-v0.2.0)

## 0.2.3

- Added squared_distance for numerical vectors in the interpreter and native backend. Common vector built-ins avoid allocating an argument list.
- Reduced the browser and editor WebAssembly payload by stripping debugging symbols from the release build.
- Added a runnable nearest-centroid example and a benchmark that checks the output of each implementation.

## 0.2.0

- Build standalone executables for the typed subset through rustc.
- Run f64 arithmetic, immutable vectors, dot products, indexing and reductions.
- Execute programs in the browser playground and VS Code using the shared interpreter.
- Ship a reproducible CLI latency benchmark and a least-squares example.


All notable Blyx releases and changes are documented here.

The project is currently in alpha. Entries describe repository changes and intended capabilities only where implementation evidence exists.

## [0.1.0-alpha] - 2026-07-31

### Initial project release

- Established the Blyx project identity and open-source repository.
- Added the initial dedicated Blyx compiler frontend crates: lexer, parser, AST, semantic analysis, type checking, and BIR.
- Added the `blyxc` compiler driver.
- Added experimental runtime and standard-library crates under `library/`.
- Added early tooling prototypes for package management, formatting, language-server support, documentation, toolchain management, debugging, and profiling.
- Published the official Blyx website and interactive playground.

### Experimental language direction

The project explores AI-oriented computation, tensor types, concurrency, actors, and heterogeneous execution. These areas remain experimental and should not be interpreted as universally implemented or production-ready.

### Documentation and engineering

- Added reproducible benchmark guidance.
- Added an RFC process for language and compiler design changes.
- Added contribution, governance, security, and repository-quality documentation.

## Unreleased

Changes on `blyx-main` are development work toward future releases. Release notes should distinguish implemented behavior from planned architecture and experiments.
