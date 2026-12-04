// VS Code extension-host integration test. This directory is outside the shipped extension.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { execFileSync } = require('node:child_process');
const vscode = require('vscode');

async function execute(name) {
  const tasks = await vscode.tasks.fetchTasks();
  const task = tasks.find(candidate => candidate.name === name);
  assert.ok(task, name + ' was not registered');
  const result = new Promise((resolve, reject) => {
    const timeout = setTimeout(() => {
      listener.dispose();
      reject(new Error('Task did not finish: ' + name));
    }, 25000);
    const listener = vscode.tasks.onDidEndTaskProcess(event => {
      if (event.execution.task.name === name) {
        clearTimeout(timeout);
        listener.dispose();
        resolve(event.exitCode);
      }
    });
  });
  await vscode.tasks.executeTask(task);
  return result;
}

exports.run = async function () {
  const workspace = vscode.workspace.workspaceFolders[0].uri.fsPath;
  const extension = vscode.extensions.getExtension('RahulChaube.blyx-direct');
  assert.ok(extension, 'installed Blyx Direct extension');
  assert.ok(extension.packageJSON.version);
  assert.equal(vscode.workspace.isTrusted, true);
  const source = vscode.Uri.file(path.join(workspace, 'reading.blyx'));
  const basename = 'reading test build';
  const output = path.join(workspace, basename + (process.platform === 'win32' ? '.exe' : ''));
  // Replace the human input prompt in this temporary workspace with a fixed value.
  const input = vscode.commands.registerCommand('blyx-test.outputName', () => basename);
  try {
    const blank = await vscode.workspace.openTextDocument({language: 'jsonc', content: ''});
    await vscode.window.showTextDocument(blank);
    await vscode.commands.executeCommand('editor.action.insertSnippet', {
      langId: 'jsonc',
      name: 'Blyx Direct workspace tasks',
    });
    const originalTasks = JSON.parse(fs.readFileSync(path.join(extension.extensionPath, 'tasks.json'), 'utf8'));
    assert.deepEqual(JSON.parse(blank.getText()), originalTasks, 'snippet must preserve VS Code task variables');
    assert.equal(await execute('Blyx Direct: Check bundled packed-reading example'), 0);
    assert.equal(await execute('Blyx Direct: Check bundled status policy'), 0);
    assert.equal(await execute('Blyx Direct: Check bundled range windows'), 0);
    assert.equal(await execute('Blyx Direct: Check bundled branch counts'), 0);
    await vscode.window.showTextDocument(source);
    assert.equal(await execute('Blyx Direct: Check active file'), 0);
    assert.equal(await execute('Blyx Direct: Build active file'), 0);
    const bytes = fs.readFileSync(output);
    assert.equal(execFileSync(output, {encoding: 'utf8'}).trim(), '23 °C');
    assert.equal(await execute('Blyx Direct: Run named build'), 0);
    assert.notEqual(await execute('Blyx Direct: Build active file'), 0);
    assert.deepEqual(fs.readFileSync(output), bytes, 'repeat build must preserve the first binary');
    const broken = vscode.Uri.file(path.join(workspace, 'invalid.blyx'));
    fs.writeFileSync(broken.fsPath, 'fn main() { println!(unknown); }\n');
    await vscode.window.showTextDocument(broken);
    assert.notEqual(await execute('Blyx Direct: Check active file'), 0);
    fs.writeFileSync(path.join(workspace, 'editor-test-passed'), 'passed\n');
    console.log('Verified VS Code check, build, run, existing output and failed check');
  } finally {
    input.dispose();
  }
};
