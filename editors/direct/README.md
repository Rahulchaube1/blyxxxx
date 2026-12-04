# Blyx Direct

Blyx Direct checks saved Blyx programs and compiles them into standalone x86-64 executables. The extension includes the native compiler for your operating system and its complete Blyx source. Choose the Windows x64 or Linux x64 build for the machine hosting your workspace.

## Run a program

1. Open a local folder you trust. Create and save `reading.blyx` using the example below.
2. Create an empty `.vscode/tasks.json`. From the Command Palette, run **Snippets: Fill File with Snippet**, choose **Blyx Direct workspace tasks**, and save. For a workspace that already has tasks, merge the task entries and the input into the existing configuration. [Workspace task definitions](https://github.com/Rahulchaube1/blyxxxx/blob/direct-v0.6.0/editors/direct/tasks.json)
3. Return to the saved Blyx file. Run **Tasks: Run Task** and choose **Blyx Direct: Check active file**. The terminal displays the compiler's diagnostic on failure. A successful check exits with code 0.
4. Choose **Blyx Direct: Build active file**. Enter a new executable name such as `reading-1`. The compiler creates it beside the source file and refuses to overwrite an existing file. Windows adds the `.exe` extension.
5. Choose **Blyx Direct: Run named build** and enter `reading-1` to execute that file. After editing the source, build under a fresh name and run that new build.

```blyx
fn main() {
    print!(235 / 10);
    println!(" \u{00B0}C");
}
```

The output is `23 °C`. The bundled `starter` directory contains a complete workspace with a longer version of the example. Copy the directory to a writable location before opening it.

## Decode a packed sensor reading

Choose **Tasks: Run Task → Blyx Direct: Check bundled packed-reading example** to check the example supplied with your installed compiler. To run or change it, open `packed-reading.blyx` in the copied starter workspace and use the build and run tasks. The program tests a ready bit, extracts a four-bit channel and a ten-bit reading, then toggles the ready bit. Its output is:

```text
ready: true
channel: 10
reading: 300
ready after toggle: false
```

## Try a status policy

Choose **Tasks: Run Task → Blyx Direct: Check bundled status policy**. The program uses a typed `match` expression to select an action from a status code. To execute it, open `status-policy.blyx` in your copy of the starter, then build and run it. The four cases print `accept`, `retry`, `investigate` and `retry budget exhausted`, in that order.

## Iterate over window offsets

Choose **Blyx Direct: Check bundled range windows** in the task picker. Open `range-windows.blyx` in a copy of the starter and build it to print the offsets 0, 4, 8 and 12. A final inclusive range visits 9223372036854775807 exactly once. Try changing the upper bound to see which offsets enter the loop.

## Count delay thresholds

Choose **Blyx Direct: Check bundled branch counts** to try the 0.6.0 compiler. Open `branch-count.blyx` in the writable starter to build and run it. Eight simulated delays fall into three groups. Delays below 5 milliseconds occur three times, those from 5 through 7 milliseconds occur three times, and delays of at least 8 milliseconds occur twice. Change either threshold and run the program again.

## Build from a terminal

The installed extension contains `bin/blyxc` on Linux and `bin/blyxc.exe` on Windows. With that directory on your PATH, you can check or build several source files together. Give each build a new output filename.

```sh
blyxc check reading.blyx
blyxc build reading.blyx -o reading-2
```

For Windows use `reading-2.exe` as the output. The target matches the installed compiler's operating system. The extension works in trusted filesystem workspaces with VS Code process tasks. The separate **Blyx Language** extension can supply syntax highlighting and its browser interpreter alongside this one.

[Blyx Direct guide](https://doc.blyx-lang.space/guide/native-builds) · [Compiler release and checksums](https://github.com/Rahulchaube1/blyxxxx/releases/tag/direct-v0.6.0) · [Blyx on GitHub](https://github.com/Rahulchaube1/blyxxxx)
