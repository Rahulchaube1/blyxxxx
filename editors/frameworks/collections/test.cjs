const assert = require("node:assert/strict");
const fs = require("node:fs");
const Module = require("node:module");
const path = require("node:path");

async function main() {
  const folder = path.resolve(process.argv[2]);
  const catalog = require(path.join(folder, "catalog.json"));
  const manifest = require(path.join(folder, "package.json"));
  const flightdeck = manifest.name === "blyx-flightdeck";
  const prefix = flightdeck ? "blyxFlightdeck" : "blyxWorkbench";
  const commands = new Map();
  let selection, copied, opened, action, installed = true, executed;
  const api = {
    commands: { registerCommand: (id, fn) => commands.set(id, fn),
      getCommands: () => ["blyx.runFrameworkExample"], executeCommand: (...args) => { executed = args; } },
    extensions: { getExtension: () => installed ? { activate: async () => {} } : undefined },
    Uri: { joinPath: (base, ...parts) => path.join(base, ...parts) },
    env: { clipboard: { writeText: text => { copied = text; } } },
    window: {
      showQuickPick: items => typeof items[0] === "string" ? action || items[0] : items.find(item => item.entry === selection),
      showTextDocument: file => { opened = file; },
      showInformationMessage: (text, option) => option
    },
    workspace: { openTextDocument: file => { assert.ok(fs.existsSync(file)); return file; } }
  };
  const original = Module._load;
  try {
    Module._load = function(name, ...args) { return name === "vscode" ? api : original.call(this, name, ...args); };
    require(path.join(folder, "extension.cjs")).activate({
      extensionUri: folder, extension: { packageJSON: manifest }, subscriptions: []
    });
  } finally { Module._load = original; }
  for (const entry of catalog) {
    selection = entry;
    await commands.get(prefix + ".browse")();
    assert.equal(opened, path.join(folder, ...entry.source.split("/")));
    await commands.get(prefix + ".copyInstall")();
    assert.equal(copied, "nest add " + entry.nestSlug + "@" + entry.version);
    copied = undefined;
    await commands.get(prefix + ".copyVerification")();
    assert.equal(copied, entry.kind === "framework" ? "blyxc native-run vendor/" + entry.nestSlug + "/verify_install.blyx" : undefined);
    if (entry.kind === "framework") {
      for (const [label, file] of [["Open batch example",entry.batchExample],["Open batch expected output",entry.expectedOutput],
        ["Open window example",entry.windowExample],["Open window expected output",entry.windowOutput]]) {
        action = label;
        await commands.get(prefix + ".examples")();
        assert.equal(opened,path.join(folder,...file.split("/")));
      }
      action = "Run installed framework example";
      await commands.get(prefix + ".examples")();
      assert.deepEqual(executed,["blyx.runFrameworkExample",entry.editorId]);
      installed = false;
      await commands.get(prefix + ".examples")();
      assert.deepEqual(executed,["workbench.extensions.search","@id:"+entry.editorId]);
      installed = true;
      action = undefined;
    }
  }
  selection = undefined;
  copied = undefined;
  await commands.get(prefix + ".copyInstall")();
  assert.equal(copied, undefined);
  console.log("Verified source browsing, pinned install and framework checks for " + catalog.length + " entries.");
}
main().catch(error => { console.error(error); process.exitCode = 1; });
