# Blyx Language for VS Code

Write and run Blyx programs in desktop VS Code. The extension highlights `.blyx` files, checks syntax as you type, and runs single-file programs with a bundled WebAssembly bytecode VM. Work with CSV fields, JSON values, Unicode text and timers offline. A saved program that imports a project module runs through the general Blyx CLI.

[Language guide](https://doc.blyx-lang.space/) · [Browser playground](https://www.blyx-lang.space/play) · [Extension source](https://github.com/Rahulchaube1/blyxxxx/tree/blyx-main/editors/code)

## Install and run your first file

1. In the Extensions view, search for the exact ID `RahulChaube.blyx-language` and install **Blyx Language**. The extension supports desktop VS Code 1.80 and later. [Visual Studio Marketplace](https://marketplace.visualstudio.com/items?itemName=RahulChaube.blyx-language) · [Open VSX](https://open-vsx.org/extension/RahulChaube/blyx-language)
2. Create `readings.blyx` and paste the program below.
3. Click the play button in the editor title bar or choose **Blyx: Run File** from the Command Palette. The **Blyx** output channel displays `7.5`.

```blyx
fn main() {
    let readings = [5.0, 7.0, 9.0];
    let weights = [1.0, 1.0, 2.0];
    println!(dot(readings, weights) / sum(weights));
}
```

Change the last weight from `2.0` to `1.0` and run again before saving. The result becomes `7`, the ordinary mean of the three readings. [Run the example online](https://www.blyx-lang.space/play?example=weighted-mean)

## Work with data and timers offline

Use `std::csv` for quoted fields, `std::json` to select a value by JSON Pointer, and `std::unicode` to count or index Unicode scalars. Choose **Blyx: Run File** to try the station-record example in an unsaved editor. [Open the example and copy its source](https://www.blyx-lang.space/play?example=station-records)

### Wait for a deadline

```blyx
use std::rt;

fn main() {
    let start = clock_ns();
    sleep_us(2000);
    println!(clock_ns() - start >= 2000000);
}
```

Choose **Blyx: Run File**. The worker yields for at least 2,000 microseconds and prints `true`. `deadline_wait` accepts an absolute nanosecond timestamp from the same clock. Browser and operating-system scheduling can wake a timer later than requested. The editor's eight-second execution limit applies to waits. [Try four deadlines in the playground](https://www.blyx-lang.space/play?example=timed-samples)

## Editing and diagnostics

| In the editor | What happens |
| --- | --- |
| Open or edit a Blyx file | The parser checks the current text and reports syntax errors in the editor and Problems panel. |
| Type a snippet prefix such as `fn` | Select the Blyx completion to insert a function template. |
| Choose **Blyx: Run File** | Single-file programs using the bundled standard modules run in a local worker. Projects with local imports run from a trusted workspace with the general CLI. Output and execution errors appear in the **Blyx** channel. |

For a quick diagnostic check, remove the closing brace from `readings.blyx`. Restore it to clear the parser error. If the run command is unavailable, check that the active editor’s language mode is **Blyx**. [Editor walkthrough](https://doc.blyx-lang.space/guide/editor) · [Diagnostics guide](https://doc.blyx-lang.space/guide/diagnostics)

## Interpreter and native builds

Use `squared_distance(a, b)` to compare positions or `cosine_similarity(a, b)` to compare directions in the offline interpreter. Both operate on numerical vectors of equal length. Interpreter runs have a one-million-step budget and an eight-second worker timeout. [Compiler downloads](https://www.blyx-lang.space/download) · [Native build guide](https://doc.blyx-lang.space/guide/native-builds)

### Run a project with imports

Open the folder containing the program and its modules, then save any edited dependencies. The play button saves the active file and uses the general Blyx CLI for project imports. A CLI built from this revision executes numerical modules on the bytecode VM and selects a native build for transitive host I/O imports. Older CLIs use their original native project runner. Run a Nest package’s main.blyx to load its vendored dependencies. The progress notification supports cancellation. [CLI installation](https://www.blyx-lang.space/download)

For a scratch file, **Blyx: Run in Bundled Interpreter** executes the current buffer with the local WebAssembly interpreter. Single-file runs work before saving.

### Run an installed framework’s example

Install an individual framework editor such as **Blyx Wren**, then open a workspace you trust. On the machine running the extension host, install the general Blyx CLI and its native toolchain. Run **Blyx: Run Installed Framework Example** from the Command Palette, choose the framework, and choose an example the installed edition supplies. Current editions offer **Starter example**, **Batch example** and **Window example**. Earlier editions retain their original choices. [Framework packages](https://nest.blyx-lang.space/)

The extension builds a temporary copy of the shipped project. Its output and comparison appear in the **Blyx** output channel. On a difference, the report shows the first differing line and column, the expected text and the text produced. Comparison accepts Windows and Unix line endings and preserves spaces and blank lines. Use **Blyx › General CLI Path** in User Settings to select `blyxc` if VS Code cannot find it. You can cancel a running example from the progress notification.

### Build, run and rebuild a native executable

For the self-hosted compiler on Windows or Linux x64, set **Blyx › Native Backend** to `selfhost`. The native build and run commands then request `--backend selfhost` from the general CLI. Choose `auto` for the compiler default. An installed standalone Direct compiler always uses its own backend. [Reproduce the million-row native benchmark](https://www.blyx-lang.space/benchmarks#stream-score)

Open a saved program in a trusted local workspace and choose **Blyx: Build Native Executable** or **Blyx: Build and Run Native Executable**. The Blyx output channel includes the executable’s full path in VS Code’s workspace storage. Repeat the command after editing. Each build starts in a fresh directory and replaces the previous successful output when it succeeds. Use **Blyx: Check with Native Compiler** to check the file.

Set **Blyx › General CLI Path** to the installed general compiler. Otherwise the extension discovers blyxc on PATH. You can also select a standalone Direct compiler in **Blyx › Direct Compiler Path**, or use the installed platform-specific Blyx Direct extension.

### Navigate and debug source

With the matching local CLI, hover over a function, parameter or local binding to see its declaration. **Go to Definition** follows public functions imported from another module. **Rename Symbol** applies edits to related source files and respects local shadowing. An identifier already used in an affected document is rejected to avoid capturing existing references. The stdio server is also available to other editors as `blyx lsp`.

Press **F5** or choose **Blyx: Debug File** on a saved single-file VM program. Set line breakpoints, inspect the Call Stack and Locals, or step into, over and out of function calls. The debugger runs the original bytecode VM. Conditions, logpoints, native binary debugging and imported-program debugging are outside this adapter’s current scope. Other DAP clients can launch `blyx dap`.

## Project and support

Blyx was created by Rahul Chaube. To report an editor issue, include your editor and extension versions, a small `.blyx` file, and the output you expected. [Issue tracker](https://github.com/Rahulchaube1/blyxxxx/issues) · [Blyx website](https://www.blyx-lang.space/) · [Rahul on GitHub](https://github.com/Rahulchaube1) · [Rahul on LinkedIn](https://www.linkedin.com/in/rahulchaube1)

## Connect with Rahul Chaube

[Portfolio](https://www.rahulchaube1.com/) · [GitHub](https://github.com/Rahulchaube1) · [LinkedIn](https://www.linkedin.com/in/rahulchaube1) · [Hugging Face](https://huggingface.co/oncody) · [X](https://x.com/RahulChaube_) · [EverestQ](https://www.everestqai.com/) · [Contact](https://www.rahulchaube1.com/contact)

[Blyx website](https://www.blyx-lang.space/) · [BlyxTorch](https://www.blyx-lang.space/packages/blyxtorch) · [Handbook](https://doc.blyx-lang.space/) · [Community](https://www.blyx-lang.space/community)

Support Rahul’s open-source work through [GitHub Sponsors](https://github.com/sponsors/Rahulchaube1) or [Buy Me a Coffee](https://buymeacoffee.com/rahulchaube).
