const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const { execFileSync } = require("node:child_process");
const vscode = require("vscode");

const delay = ms => new Promise(resolve => setTimeout(resolve, ms));

exports.run = async function run() {
  const extension = vscode.extensions.getExtension("RahulChaube.blyx-language");
  await extension.activate();
  const folder = vscode.workspace.workspaceFolders[0];
  const file = vscode.Uri.joinPath(folder.uri,"main.blyx");
  const doc = await vscode.workspace.openTextDocument(file);
  const editor = await vscode.window.showTextDocument(doc);
  let definitions = [];
  for (let i = 0; i < 40 && !definitions.length; i++) {
    await delay(150);
    definitions = await vscode.commands.executeCommand("vscode.executeDefinitionProvider", file, new vscode.Position(2, 14));
  }
  assert.equal(definitions.length,1,"real VS Code definition provider");
  assert.equal(definitions[0].uri.fsPath,path.join(folder.uri.fsPath,"numbers.blyx"));
  const hovers=await vscode.commands.executeCommand("vscode.executeHoverProvider",file,new vscode.Position(2,14));
  assert.ok(hovers.length,"real VS Code hover provider");
  const edits=await vscode.commands.executeCommand("vscode.executeDocumentRenameProvider",file,new vscode.Position(2,14),"increment");
  assert.deepEqual(edits.entries().map(([u])=>path.basename(u.fsPath)).sort(),["main.blyx","numbers.blyx"]);
  const commands=await vscode.commands.getCommands();
  assert.ok(commands.includes("blyx.debug"));
  const bin=await vscode.commands.executeCommand("blyx.buildNative");
  assert.ok(bin,"build command returned its native output path");
  const execute=()=>execFileSync(bin,{encoding:"utf8"}).trim();
  assert.equal(execute(),"5");
  await editor.edit(builder=>builder.replace(new vscode.Range(2,18,2,19),"8"));
  assert.equal(await vscode.commands.executeCommand("blyx.runNative"),bin);
  assert.equal(execute(),"9");
  const good=await fs.readFile(bin);
  await editor.edit(builder=>builder.replace(new vscode.Range(2,13,2,17),"missing"));
  assert.equal(await vscode.commands.executeCommand("blyx.buildNative"),undefined);
  assert.deepEqual(await fs.readFile(bin),good,"failed compile must preserve the last good binary");
  if (process.arch === "x64" && ["win32", "linux"].includes(process.platform)) {
    const numericFile = vscode.Uri.joinPath(folder.uri, "score.blyx");
    await fs.writeFile(numericFile.fsPath, "fn main() { println!(dot([2,3],[4,5])); }\n");
    await vscode.window.showTextDocument(await vscode.workspace.openTextDocument(numericFile));
    const settings = vscode.workspace.getConfiguration("blyx", numericFile);
    await settings.update("nativeBackend", "selfhost", vscode.ConfigurationTarget.Workspace);
    const binary = await vscode.commands.executeCommand("blyx.runNative");
    assert.ok(binary, "the selected self-hosted backend produced an executable");
    assert.equal(execFileSync(binary, { encoding: "utf8" }).trim(), "23");
    const reference = path.join(folder.uri.fsPath, process.platform === "win32" ? "reference.exe" : "reference");
    execFileSync(settings.get("generalCliPath"), ["build", numericFile.fsPath, "--backend", "selfhost", "-o", reference]);
    assert.deepEqual(await fs.readFile(binary), await fs.readFile(reference), "the editor used the requested backend");
  }
  await fs.writeFile(path.join(folder.uri.fsPath,"desktop-tools-passed"),"pass\n");
};
