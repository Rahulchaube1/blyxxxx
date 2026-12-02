// Exercise the commands registered by the extension with a real companion compiler.
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const os = require("node:os");
const path = require("node:path");
const Module = require("node:module");

async function test() {
  const compiler = path.resolve(process.argv[2]);
  const file = path.resolve(process.argv[3]);
  const stage = await fs.mkdtemp(path.join(os.tmpdir(), "Blyx editor command "));
  try {
    const bin = path.join(stage, "bin", process.platform === "win32" ? "blyxc.exe" : "blyxc");
    await fs.mkdir(path.dirname(bin));
    await fs.copyFile(compiler, bin);
    await fs.chmod(bin, 0o755);
    const lines = [], commands = new Map(), document = { uri: { scheme: "file", fsPath: file },
      fileName: file, languageId: "blyx", isDirty: false };
    const mock = {
      commands: { registerCommand: (name, fn) => commands.set(name, fn) },
      extensions: { getExtension: id => { assert.equal(id, "RahulChaube.blyx-direct"); return { extensionPath: stage }; } },
      languages: { createDiagnosticCollection: () => ({}) },
      window: {
        activeTextEditor: { document },
        createOutputChannel: () => ({ appendLine: line => lines.push(line), show: () => {} }),
        showInformationMessage: text => lines.push(text),
        showErrorMessage: text => lines.push(text),
        showOpenDialog: () => { throw new Error("The companion compiler should be discovered."); }
      },
      workspace: { isTrusted: true, textDocuments: [],
        getConfiguration: () => ({ inspect: () => ({}) }), onDidOpenTextDocument: () => {},
        onDidChangeTextDocument: () => {}, onDidCloseTextDocument: () => {} }
    };
    const original = Module._load;
    try {
      Module._load = function (name, ...args) {
        return name === "vscode" ? mock : original.call(this, name, ...args);
      };
      require("../editors/code/src/extension").activate({ subscriptions: [] });
    } finally { Module._load = original; }
    await commands.get("blyx.checkNative")();
    assert.deepEqual(lines, ["Blyx Direct checked " + file]);
    mock.workspace.isTrusted = false;
    await commands.get("blyx.checkNative")();
    assert.match(lines[1], /trusted local workspace/);
    console.log("Verified native check discovery and workspace trust using the installed command handler.");
  } finally { await fs.rm(stage, { recursive: true, force: true }); }
}
test().catch(error => { console.error(error); process.exitCode = 1; });
