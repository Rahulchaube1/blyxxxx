# Working with a Blyx project

The project command and editor services described here are available in the source checkout. The standalone compiler command retains its existing interface. Both names can be built with one command.

~~~sh
cargo build --release -p blyxc --bins
~~~

Put the build directory on PATH, or use the absolute path to its binaries. Nest handles package installation and submission. Install the official Nest client alongside the compiler or on PATH.

~~~sh
blyx new workshop
cd workshop
blyx check
blyx run
blyx build
blyx test
blyx fmt --check
blyx doc
blyx add moments@0.1.0
blyx install
~~~

Projects start with a Blyx.toml, main.blyx and tests/smoke.blyx. Running a command in a subdirectory locates the nearest project manifest. Existing projects with src/main.blyx also work. A source path given on the command line selects an individual file. Build accepts the documented backend selectors and output option. [Cross-compilation and incremental builds](build-targets.md) covers Linux ELF output from other hosts, external cross-linkers and repeated builds. The self-hosted backend emits executables for its supported language subset on Windows or Linux x86-64.

The [standard data modules](standard-data.md) cover Unicode text, CSV, JSON and the native HTTP client. The bytecode VM resolves local modules and numerical Nest packages. Each module can call its private functions and the public functions of explicit imports. A private name in one module can also be used in another. Cycles or colliding public imports produce diagnostics. Running the unmodified Moments 0.1.0 example prints 3, 12 and 2 with an empty PATH after package installation. A transitive host I/O import or explicit program arguments select the native runner and require its toolchain. A failed VM program returns its own error.

Test executes each Blyx program under tests/ and checks the process status. A matching basename.expected.txt file enables a full stdout comparison with normalized line endings. The formatter uses lexer tokens to indent delimiters and preserves multiline literal contents. Doc writes public function signatures to target/doc/index.md. Explain looks up a diagnostic code.

~~~sh
blyx explain E0001
blyx lsp
blyx dap
~~~

Multiline syntax errors show the first and last affected lines and an exclusive end
position. The terminal uses one-based source columns and aligns underlines to
display cells. The language server reports the same source range in zero-based UTF-16
positions. For item keywords, both suggest a spelling when there is a single close match.

| Code | When it appears | Example |
| --- | --- | --- |
| `E0101` | A variable or function cannot be resolved. The interpreter looks for a unique nearby name in the active scope. | With `let samples = 4;`, using `sampels` suggests `samples`. A directly imported public function can also be suggested. |
| `E0102` | A numeric or Boolean operation receives an incompatible kind of value. The direct ELF backend also uses this code when a declared type differs from the supplied type. | If `count` is an integer, `if count != 0 { … }` tests whether it is nonzero. |

Use `blyx explain E0101` or `blyx explain E0102` for more detail. `blyx check`
checks syntax. Runtime diagnostics appear when the interpreter reaches the expression.

The LSP server uses Content-Length framing over standard input and output, full document synchronization, UTF-16 positions, parser diagnostics, function signatures, explicitly typed parameters, and local bindings. Definition lookup and public function rename follow direct imports. Public rename scans the project folders for unopened consumers. Duplicate names that might capture references are rejected.

The DAP adapter supports launching saved, single-file programs on the bytecode VM, exact line breakpoints, entry stops, pause/continue, step-in, step-over, step-out, source stacks, local values and output. Every stop occurs at an instrumented bytecode statement. Breakpoints on non-executable lines are returned as unverified. Native DWARF/PDB symbols and debugging across imported files are outside this adapter's scope.

Run `python tools/test-language-tools.py target/debug/blyx` after a debug build to exercise the normal command line, LSP and DAP protocols. On Windows use target/debug/blyx.exe. The optional --nest and --registry paths test an actual pinned Moments release against a loopback Nest registry. The test reads the existing archive and runs its program with an empty PATH.

The command `blyx publish` delegates to the official Nest client. Run `nest publish --help` for packaging and submission options supported by the installed version.

See [Choosing an execution profile](execution-profiles.md) for an explicit native build and a runnable cross-profile boundary test.
