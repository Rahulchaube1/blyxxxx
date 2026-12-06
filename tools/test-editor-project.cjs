// Exercise the registered Run File command with real modules, CLI and interpreter.
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const os = require("node:os");
const path = require("node:path");
const Module = require("node:module");
const { once, EventEmitter } = require("node:events");
const { usesModules } = require("../editors/code/src/project");

async function main() {
  const compiler = path.resolve(process.argv[2]);
  const folder = await fs.mkdtemp(path.join(os.tmpdir(), "Blyx module project "));
  const program = path.join(folder, "main.blyx");
  const uri = { scheme: "file", fsPath: program, toString: () => program };
  let source = "use readings;\nfn main() { println!(next(4)); }";
  const expected = "5";
  const warnings = [], errors = [], messages = [], commands = new Map();
  const ready = new EventEmitter();
  const noOp = () => ({ dispose() {} });
  const doc = { uri, languageId: "blyx", version: 1, isDirty: true, save: async () => {
    await fs.writeFile(program, source); doc.isDirty = false; return true;
  }, getText: () => source, lineAt: () => ({ text: source }), lineCount: 1 };
  const output = { clear() { messages.length = 0; }, append: x => messages.push(x),
    appendLine: x => messages.push(x + "\n"), show: () => ready.emit("output") };
  let workspaceFolder = { uri: { fsPath: folder, scheme: "file" } }, cancel = false;
  const api = {
    debug: {registerDebugAdapterDescriptorFactory:noOp,registerDebugConfigurationProvider:noOp},
    languages: {registerHoverProvider:noOp,registerDefinitionProvider:noOp,registerRenameProvider:noOp, createDiagnosticCollection: () => ({ set() {}, dispose() {} }) },
    commands: { registerCommand: (id, cb) => { commands.set(id, cb); return noOp(); } },
    workspace: { onDidGrantWorkspaceTrust:noOp, isTrusted: true, textDocuments: [], getWorkspaceFolder: () => workspaceFolder,
      getConfiguration: () => ({ inspect: () => ({ globalValue: compiler }) }), asRelativePath: () => "main.blyx",
      onDidOpenTextDocument: noOp, onDidChangeTextDocument: noOp, onDidCloseTextDocument: noOp },
    window: { createOutputChannel: () => output, activeTextEditor: { document: doc },
      withProgress: (_, cb) => cb({}, { isCancellationRequested: cancel, onCancellationRequested: noOp }),
      showInformationMessage: msg => warnings.push(msg), showErrorMessage: msg => errors.push(msg) },
    ProgressLocation: { Notification: 1 }, DiagnosticSeverity: { Error: 1 },
    Range: class {}, Diagnostic: class {}
  };
  const realLoad = Module._load;
  const subscriptions = [];
  try {
    await fs.writeFile(path.join(folder, "readings.blyx"), "pub fn next(x: i64) -> i64 { x + 1 }");
    Module._load = function (id, ...rest) {
      return id === "vscode" ? api : realLoad.call(this, id, ...rest);
    };
    require("../editors/code/src/extension").activate({ subscriptions });
    Module._load = realLoad;
    for (const text of ['// use abc', '/* nested /* */ use thing */', '"use f::x"', "'u'", "reuse unused uses",
      'println!("escaped \\" use");', "πuse", "useful"]) assert.equal(usesModules(text), false, text);
    assert.equal(usesModules("/* /* */ */ use readings::next;"), true);
    assert.equal(usesModules("use std /* nested /* clock */ */ :: rt; fn main() {}"), false);
    assert.equal(usesModules("use std::rt;\nuse vendor::sample;"), true);
    assert.equal(usesModules("use std::rt::other;"), true);
    assert.equal(usesModules("use std::json; use std::csv; use std::unicode;"), false);
    assert.equal(usesModules("use std::json; use std::http;"), true);
    assert.equal(usesModules("use std::runtime;"), true);
    const run = commands.get("blyx.run");
    await run();
    assert.deepEqual(errors, [], messages.join(""));
    assert.equal(messages.join("").trim(), expected);
    assert.equal(await fs.readFile(program, "utf8"), source, "dirty source was saved");
    if (process.argv[3]) {
      const fixture = path.resolve(process.argv[3]);
      await fs.cp(fixture, folder, { recursive: true });
      source = await fs.readFile(program, "utf8");
      await run();
      assert.deepEqual(errors, []);
      const expectedOutput = await fs.readFile(path.join(fixture, "expected.txt"), "utf8");
      assert.equal(messages.join("").replace(/\r\n/g, "\n"), expectedOutput.replace(/\r\n/g, "\n"));
      console.log("Packaged project output:", JSON.stringify(messages.join("")));
    }
    api.workspace.isTrusted = false;
    await run();
    assert.match(warnings.pop(), /trusted workspace/);
    api.workspace.isTrusted = true;
    const local = workspaceFolder;
    workspaceFolder = undefined;
    await run();
    assert.match(warnings.pop(), /workspace folder/);
    workspaceFolder = local;
    doc.uri.scheme = "untitled";
    await run();
    assert.match(warnings.pop(), /workspace folder/);
    doc.uri.scheme = "file";
    cancel = true;
    await run();
    assert.deepEqual(errors, []);
    cancel = false;
    source = "use absent::broken; fn main() { println!(broken()); }";
    doc.isDirty = true;
    await run();
    assert.match(errors.pop(), /could not run/);
    assert.match(messages.join(""), /absent|broken/);
    source = 'fn main() { println!("use is text"); }';
    for (const id of ["blyx.run", "blyx.runInInterpreter"]) {
      const done = once(ready, "output", { signal: AbortSignal.timeout(10000) });
      await commands.get(id)();
      await done;
      assert.equal(messages.join("").trim(), "use is text");
    }
  } finally {
    Module._load = realLoad;
    for (const item of subscriptions) item?.dispose?.();
    await fs.rm(folder, { recursive: true, force: true });
  }
  console.log("Passed Run File imports, saving, trust, cancellation, missing module and both offline interpreter commands.");
}

main().catch(error => { console.error(error); process.exitCode = 1; });
