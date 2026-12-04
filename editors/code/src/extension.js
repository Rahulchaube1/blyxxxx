const vscode = require("vscode");
const path = require("node:path");
const { buildNative, checkNative } = require("./direct");
const { registerFrameworkCommand } = require("./frameworks");
const { usesModules, runProjectDocument } = require("./project");
const { Worker } = require("node:worker_threads");

function activate(context) {
  const diagnostics = vscode.languages.createDiagnosticCollection("blyx");
  const output = vscode.window.createOutputChannel("Blyx");
  const pending = new Map();
  registerFrameworkCommand(vscode, context, output);

  async function selectDirectCompiler() {
    const configured = vscode.workspace.getConfiguration("blyx").inspect("directCompilerPath")?.globalValue;
    if (configured) return configured;
    const bundled = vscode.extensions.getExtension("RahulChaube.blyx-direct");
    if (bundled) {
      return path.join(bundled.extensionPath, "bin", process.platform === "win32" ? "blyxc.exe" : "blyxc");
    }
    const picked = await vscode.window.showOpenDialog({
      canSelectMany: false, canSelectFiles: true, canSelectFolders: false, openLabel: "Select Blyx Direct compiler"
    });
    return picked?.[0]?.scheme === "file" ? picked[0].fsPath : undefined;
  }

  async function nativeCommand(build) {
    const doc = vscode.window.activeTextEditor?.document;
    if (!vscode.workspace.isTrusted || doc?.languageId !== "blyx" || doc.uri.scheme !== "file") {
      return vscode.window.showInformationMessage("Open a saved Blyx file in a trusted local workspace to use Blyx Direct.");
    }
    if (process.arch !== "x64" || !["win32", "linux"].includes(process.platform)) {
      return vscode.window.showInformationMessage("Blyx Direct currently targets Windows x64 and Linux x64.");
    }
    if (doc.isDirty && !await doc.save()) return;
    try {
      const compiler = await selectDirectCompiler();
      if (!compiler) return;
      if (build) {
        const input = path.parse(doc.uri.fsPath);
        const target = await vscode.window.showSaveDialog({
          defaultUri: vscode.Uri.file(path.join(input.dir, input.name + (process.platform === "win32" ? ".exe" : ""))),
          saveLabel: "Build to a new file"
        });
        if (!target || target.scheme !== "file") return;
        await buildNative(compiler, doc.uri.fsPath, target.fsPath);
        output.appendLine("Built " + target.fsPath);
      } else {
        await checkNative(compiler, doc.uri.fsPath);
        output.appendLine("Blyx Direct checked " + doc.fileName);
      }
      output.show(true);
    } catch (error) {
      const detail = [error.stderr, error.stdout].map(value => value?.trim()).filter(Boolean).join("\n") || error.message;
      output.appendLine(detail);
      output.show(true);
      vscode.window.showErrorMessage("Blyx Direct reported an error. See the Blyx output channel.");
    }
  }

  function cancel(key) {
    const job = pending.get(key);
    if (job) {
      clearTimeout(job.timer);
      if (job.worker) void job.worker.terminate();
      pending.delete(key);
    }
  }

  function schedule(doc, run = false) {
    if (doc.languageId !== "blyx") return;
    const key = doc.uri.toString();
    cancel(key);
    const version = doc.version;
    const job = {};
    pending.set(key, job);
    job.timer = setTimeout(() => {
      const worker = new Worker(path.join(__dirname, "worker.mjs"), { workerData: { source: doc.getText(), run } });
      job.worker = worker;
      function finish(result) {
        if (pending.get(key) !== job) return;
        cancel(key);
        if (doc.isClosed || doc.version !== version) return;
        diagnostics.set(doc.uri, result.diagnostics.map(d => {
          const line = Math.min(doc.lineCount - 1, Math.max(0, (d.line || 1) - 1));
          const text = doc.lineAt(line).text;
          const column = Array.from(text).slice(0, Math.max(0, (d.column || 1) - 1)).join("").length;
          return new vscode.Diagnostic(new vscode.Range(line, column, line, Math.min(text.length, column + 1)), d.message, vscode.DiagnosticSeverity.Error);
        }));
        if (run) {
          output.clear();
          output.append(result.output);
          for (const d of result.diagnostics) output.appendLine((d.line ? d.line + ":" + d.column + "  " : "") + d.message);
          output.show(true);
        }
      }
      worker.once("message", finish);
      const failed = message => finish({ output: "", diagnostics: [{ message }] });
      worker.once("error", error => failed(error.message));
      worker.once("exit", code => { if (code) failed("Blyx worker exited with code " + code); });
      job.timer = setTimeout(() => failed("Blyx exceeded the 8 second editor limit."), 8000);
    }, run ? 0 : 300);
  }

  context.subscriptions.push(diagnostics, output,
    vscode.workspace.onDidOpenTextDocument(doc => schedule(doc)),
    vscode.workspace.onDidChangeTextDocument(e => schedule(e.document)),
    vscode.workspace.onDidCloseTextDocument(doc => { cancel(doc.uri.toString()); diagnostics.delete(doc.uri); }),
    vscode.commands.registerCommand("blyx.run", () => {
      const doc = vscode.window.activeTextEditor?.document;
      if (doc?.languageId !== "blyx") return vscode.window.showInformationMessage("Open a Blyx program to run it.");
      if (usesModules(doc.getText())) return runProjectDocument(vscode, output, doc);
      schedule(doc, true);
    }),
    vscode.commands.registerCommand("blyx.runInInterpreter", () => {
      const doc = vscode.window.activeTextEditor?.document;
      if (doc?.languageId === "blyx") schedule(doc, true);
    }),
    vscode.commands.registerCommand("blyx.checkNative", () => nativeCommand(false)),
    vscode.commands.registerCommand("blyx.buildNative", () => nativeCommand(true)),
    { dispose() { for (const key of pending.keys()) cancel(key); } }
  );
  for (const doc of vscode.workspace.textDocuments) schedule(doc);
}
module.exports = { activate };
