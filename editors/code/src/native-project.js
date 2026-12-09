const fs = require("node:fs/promises");
const path = require("node:path");
const os = require("node:os");
const { createHash } = require("node:crypto");
const { execFile } = require("node:child_process");
const { promisify } = require("node:util");
const { findCompiler } = require("./frameworks");

const execute = promisify(execFile);

async function compilerFor(vscode) {
  const settings = vscode.workspace.getConfiguration("blyx");
  const direct = settings.inspect("directCompilerPath")?.globalValue;
  const general = settings.inspect("generalCliPath")?.globalValue;
  if (general) return findCompiler(general);
  if (direct) return direct;
  try { return await findCompiler(); } catch (error) {
    const extension = vscode.extensions.getExtension("RahulChaube.blyx-direct");
    if (!extension) throw error;
    return path.join(extension.extensionPath, "bin", process.platform === "win32" ? "blyxc.exe" : "blyxc");
  }
}

// Publish an executable from a fresh staging directory. A failed compiler cannot
// destroy the last good build, even if this compiler refuses to replace a file.
async function nativeAction(action, { compiler, source, cwd, storage, signal, output, backend = "auto" }) {
  if (![compiler, source, cwd, storage].every(p => typeof p === "string" && path.isAbsolute(p))) {
    throw new Error("The compiler, workspace, source and build directory must have absolute paths.");
  }
  const options = { cwd, signal, shell: false, windowsHide: true, encoding: "utf8",
    maxBuffer: 4 * 1024 * 1024, timeout: 120000 };
  const version = (await execute(compiler, ["--version"], options)).stdout.trim();
  if (!/^blyxc(?: direct)? \d+\.\d+\.\d+(?:[-+][\w.-]+)?$/.test(version)) {
    throw new Error("Select the general Blyx compiler or a Blyx Direct compiler in User Settings.");
  }
  if (action === "check") {
    const result = await execute(compiler, ["check", source], options);
    output.append(result.stdout);
    return;
  }
  const id = createHash("sha256").update(await fs.realpath(source)).digest("hex");
  const targetDir = path.join(storage, "native", id);
  await fs.mkdir(targetDir, { recursive: true });
  // Native linkers on Windows may reject long paths inside VS Code workspaceStorage.
  // Build under a short OS temp path, then atomically install on the destination volume.
  const stage = await fs.mkdtemp(path.join(os.tmpdir(), "bx-"));
  const name = path.parse(source).name + (process.platform === "win32" ? ".exe" : "");
  const candidate = path.join(stage, process.platform === "win32" ? "program.exe" : "program");
  const outputPath = path.join(targetDir, name);
  try {
    const args = ["build", source, "-o", candidate];
    if (backend === "selfhost" && !version.startsWith("blyxc direct ")) args.push("--backend", "selfhost");
    await execute(compiler, args, options);
    if (action === "run") {
      // Each invocation runs its own successful build, even if another edit builds concurrently.
      const result = await execute(candidate, [], options);
      output.append(result.stdout);
      if (result.stderr) output.append(result.stderr);
    }
    const incomingDir = await fs.mkdtemp(path.join(targetDir, ".install-"));
    try {
      const incoming = path.join(incomingDir, "program");
      await fs.copyFile(candidate, incoming);
      await fs.chmod(incoming, (await fs.stat(candidate)).mode);
      await fs.rename(incoming, outputPath);
    } finally {
      await fs.rm(incomingDir, { recursive: true, force: true, maxRetries: 4 });
    }
    output.appendLine("Built " + outputPath);
    return outputPath;
  } finally {
    await fs.rm(stage, { recursive: true, force: true, maxRetries: 4, retryDelay: 100 });
  }
}

function registerNativeCommands(vscode, context, output) {
  async function command(action) {
    const doc = vscode.window.activeTextEditor?.document;
    const folder = doc?.uri.scheme === "file" && vscode.workspace.getWorkspaceFolder(doc.uri);
    if (!vscode.workspace.isTrusted || doc?.languageId !== "blyx" || folder?.uri.scheme !== "file") {
      return vscode.window.showInformationMessage("Open a saved Blyx file in a trusted workspace folder to use native commands.");
    }
    if (doc.isDirty && !await doc.save()) return;
    const controller = new AbortController();
    try {
      const compiler = await compilerFor(vscode);
      const backend = vscode.workspace.getConfiguration("blyx", doc.uri).get("nativeBackend", "auto");
      const outputPath = await vscode.window.withProgress({ location: vscode.ProgressLocation.Notification,
        title: "Blyx native " + action, cancellable: true }, async (_, token) => {
        const listener = token.onCancellationRequested(() => controller.abort());
        if (token.isCancellationRequested) controller.abort();
        output.clear();
        try {
          return await nativeAction(action, { compiler, source: doc.uri.fsPath, cwd: folder.uri.fsPath,
            storage: (context.storageUri || context.globalStorageUri).fsPath, output, signal: controller.signal, backend });
        } finally { listener.dispose(); }
      });
      output.show(true);
      return outputPath;
    } catch (error) {
      if (controller.signal.aborted) return;
      if (error.stdout) output.append(error.stdout);
      output.appendLine(error.stderr?.trimEnd() || error.message);
      output.show(true);
      void vscode.window.showErrorMessage("The Blyx native " + action + " failed. See the Blyx output channel.");
    }
  }
  for (const action of ["check", "build", "run"]) {
    context.subscriptions.push(vscode.commands.registerCommand("blyx." + action + "Native", () => command(action)));
  }
}
module.exports = { nativeAction, registerNativeCommands };
