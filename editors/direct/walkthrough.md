# Build your first executable

1. Open a local folder you trust. Save a file called `reading.blyx` containing the program below.
2. Create an empty `.vscode/tasks.json`. Open **Snippets: Fill File with Snippet** from the Command Palette and select **Blyx Direct workspace tasks**. Save the file.
3. Return to `reading.blyx`. From **Tasks: Run Task**, choose **Blyx Direct: Check active file**. A successful check exits with code 0.
4. Run **Blyx Direct: Build active file**. Enter a fresh executable name such as `reading-1`.
5. Run **Blyx Direct: Run named build** and enter the same name. The program prints `23 °C` in the task terminal.

```blyx
fn main() {
    print!(235 / 10);
    println!(" \u{00B0}C");
}
```

**Blyx Direct: Check bundled packed-reading example** checks the sensor decoder. **Blyx Direct: Check bundled status policy** checks a typed `match` that chooses how to handle a status code. Copy the extension’s `starter` directory to a writable location and open either example to build and run it.

If the folder already has a task configuration, merge the task entries and the input from the extension's `tasks.json` into the corresponding arrays. The full-file snippet replaces the content of the current editor.

To try range loops, choose **Blyx Direct: Check bundled range windows**. Build `range-windows.blyx` from the writable starter to see half-open window offsets and the inclusive maximum signed integer.

Choose **Blyx Direct: Check bundled branch counts** to check an example with a counted loop and nested conditions. Build `branch-count.blyx` and run it to print the three count totals, 3, 3 and 2.
