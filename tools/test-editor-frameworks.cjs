// Exercise the command registered by the extension with a real general Blyx CLI.
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const os = require("node:os");
const path = require("node:path");
const { registerFrameworkCommand, installedFramework, firstDifference, runExample } = require("../editors/code/src/frameworks");

async function test() {
  const compiler = path.resolve(process.argv[2]);
  const tmp = await fs.mkdtemp(path.join(os.tmpdir(), "Blyx editor test "));
  const starter = path.join(tmp, "starter");
  const vendor = path.join(starter, "vendor", "count_demo");
  const ext = { extensionPath: tmp, extensionUri: { scheme: "file" },
    packageJSON: { publisher: "RahulChaube", name: "blyx-count-demo", displayName: "Count Demo",
      version: "0.2.0", blyxFramework: { slug: "count_demo", examples: ["starter", "batch"] } } };
  try {
    await fs.mkdir(vendor, { recursive: true });
    await fs.writeFile(path.join(starter, "main.blyx"), "fn main(){println!(8);}");
    await fs.writeFile(path.join(starter, "expected.txt"), "8\r\n");
    await fs.writeFile(path.join(vendor, "batch_example.blyx"), "fn main(){println!(13);}");
    await fs.writeFile(path.join(vendor, "batch_example.expected.txt"), "13\n");
    const operations = new Map(), notices = [], log = [];
    let choice = "batch";
    const api = {
      workspace: { isTrusted: true, getConfiguration: () => ({ inspect: () => ({ globalValue: compiler }) }) },
      extensions: { all: [ext] },
      commands: { registerCommand: (id, cb) => operations.set(id, cb) },
      ProgressLocation: { Notification: 1 },
      window: {
        showInformationMessage: text => notices.push(text), showWarningMessage: text => notices.push(text),
        showErrorMessage: text => { throw new Error(text); },
        showQuickPick: items => items.find(i => i.id === choice) || items[0],
        withProgress: (_, fn) => fn({}, { onCancellationRequested: () => ({ dispose() {} }) })
      }
    };
    const output = { append: text => log.push(text), appendLine: text => log.push(text), show() {}, clear() { log.length = 0; } };
    registerFrameworkCommand(api, { subscriptions: [] }, output);
    const command = operations.get("blyx.runFrameworkExample");
    await command();
    assert.match(log.join("\n"), /13\s+Output matches/);
    assert.equal((await installedFramework(ext)).window, false);
    ext.packageJSON.blyxFramework.examples.push("window");
    await fs.writeFile(path.join(vendor, "window_example.blyx"), "fn main(){println!(21);}");
    await fs.writeFile(path.join(vendor, "window_example.expected.txt"), "21\n");
    choice = "window";
    await command();
    assert.match(log.join("\n"), /21\s+Output matches/);
    choice = "starter";
    await command("RahulChaube.blyx-count-demo");
    assert.match(log.join("\n"), /8\s+Output matches/);
    await fs.writeFile(path.join(starter, "expected.txt"), "7\n");
    await command();
    assert.match(log.join("\n"), /Line 1, column 1\nExpected "7"\nReceived "8"/);
    assert.match(notices.pop(), /differed/);
    api.workspace.isTrusted = false;
    await command();
    assert.match(notices.pop(), /trusted workspace/);
    assert.equal(firstDifference("same\r\n", "same\n"), undefined);
    assert.match(firstDifference("foo\n", "foo"), /end of output/);
    assert.match(firstDifference("hello", "hello "), /column 6/);
    assert.equal(await installedFramework({ ...ext, packageJSON: { ...ext.packageJSON, publisher: "other" } }), undefined);
    assert.equal(await installedFramework({ ...ext, packageJSON: { ...ext.packageJSON, blyxFramework: { slug: "../outside", examples:["starter"] } } }), undefined);
    delete ext.packageJSON.blyxFramework;
    await fs.mkdir(path.join(tmp, "checks"));
    await fs.writeFile(path.join(tmp, "checks", "package.json"), JSON.stringify({ version:"0.2.0", slug:"count_demo" }));
    const previous = await installedFramework(ext);
    assert.equal(previous.batch,false);
    assert.equal(previous.window,false);
    assert.equal((await runExample(previous, "starter", compiler)).stdout.trim(), "8");
    await assert.rejects(runExample(previous, "window", compiler), /unavailable/);
    const abort = new AbortController();
    abort.abort();
    await assert.rejects(runExample(previous, "starter", compiler, abort.signal), { name: "AbortError" });
    console.log("Passed packaged starter/batch runs, exact stdout differences, trust, cancellation and previous-edition discovery.");
  } finally {
    await fs.rm(tmp,{ recursive:true, force:true });
  }
}

test().catch(err => { console.error(err); process.exitCode = 1; });
