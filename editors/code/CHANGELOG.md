# Change Log

## 1.9.0

- Run `std::csv`, `std::json` and `std::unicode` in a single file with the bundled offline interpreter. The same station-record program runs in the editor and the web playground.
- Select `selfhost` in **Blyx › Native Backend** to use the installed compiler’s self-hosted backend for native build and run commands on Windows or Linux x64. The default remains `auto`.

## 1.8.0

- Build and run a saved native program directly from the Command Palette. Repeat builds preserve the last successful executable.
- Connect to the local Blyx language server for hover, definition, rename and source diagnostics.
- Launch the bytecode debugger with F5, inspect variables and step through function calls.
- These commands use the general Blyx 0.6.0 CLI. The bundled offline interpreter still runs single-file programs without installing the CLI.

## 1.7.0

- Run integer ranges, bitwise assignments, negative integer matches, and vector builtins with the bytecode VM used by the browser playground.
- Programs using `std::rt` can run offline in the editor. Timed waits yield the worker and resume the same program with its variables and execution budget intact.
- Insert `forrange` or `deadline` from the snippet list. Nested block comments now keep their comment highlighting through the outer closing marker.

## 1.6.0

- The editor's play button resolves imports from a saved local project in a trusted workspace using the general Blyx CLI. Choose **Blyx: Run in Bundled Interpreter** to run the active buffer with WebAssembly.
- Open an installed framework's window example and compare the output to its packaged reference. Older framework editions keep their starter and batch options.

## 1.5.0

- Run an installed framework’s starter or batch example from the command palette in a trusted workspace. The general Blyx CLI builds a temporary copy, and the output channel identifies the first difference from the package’s expected output.
- Existing December 2 framework editions also work with their original starter. Select the general CLI through **Blyx › General CLI Path** when it is outside the editor’s PATH.

## 1.4.2

- **Blyx: Check with Native Compiler** checks a saved file and shows its native diagnostic, including the source line and column. Checking leaves the workspace free of build artifacts.
- Native checks and builds find the platform compiler in the installed **Blyx Direct** extension. An explicit user-level compiler path takes precedence.

## 1.4.1

- Run files with the Blyx 0.3.0 interpreter. Documentation comments work in runnable programs, and diagnostics identify unfinished comments and literals.
- Insert `cosine_similarity` from the snippet list and use it offline to compare vector directions.

## 1.4.0

- Run squared_distance on numerical vectors with the offline interpreter and insert it with a snippet. The packaged WebAssembly module is 30,008 bytes smaller.

## 1.3.0

- Build a saved Blyx program in a trusted local workspace with an installed Blyx Direct compiler on Windows x64 or Linux x64. Choose a new executable filename and read build diagnostics in the Blyx output channel.

## 1.2.4

- Show the Blyx logo beside `.blyx` files in light and dark themes that support language icons.

## 1.2.3

- Expand the extension guide with a runnable example, expected output, troubleshooting, and links to the project and maintainer.

## 1.2.2

- Size the website artwork for the Visual Studio Marketplace icon limit.

## 1.2.1

- Use the Blyx website logo as the extension icon.

## 1.2.0

- Run the current buffer with the bundled Blyx interpreter.
- Receive parser diagnostics while editing, including unsaved files.
- Execute floating-point and vector math locally.

## [0.1.0-alpha]

### Added
- Blyx syntax highlighting for `.blyx` source files.
- Starter snippets for common Blyx declarations and language constructs.
- Repository and marketplace metadata aligned with the open-source Blyx project.

### Status

The extension currently provides language syntax and snippets. Full LSP diagnostics, navigation, formatting, debugging, and other editor features depend on the maturity of the corresponding Blyx tooling and are not advertised here as complete.
