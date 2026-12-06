const fs = require("node:fs/promises");
const { constants } = require("node:fs");
const { execFile } = require("node:child_process");
const { promisify } = require("node:util");
const os = require("node:os");
const path = require("node:path");
const execute = promisify(execFile);

async function installedFramework(extension) {
  const manifest = extension.packageJSON;
  if (manifest?.publisher !== "RahulChaube" || extension.extensionUri?.scheme !== "file") return;
  if (manifest.name !== "blyxtorch" && !manifest.name?.startsWith("blyx-")) return;
  let descriptor = manifest.blyxFramework;
  if (!descriptor) {
    // December 2 editions shipped a verified starter before the example descriptor existed.
    try {
      const previous = JSON.parse(await fs.readFile(path.join(extension.extensionPath, "checks", "package.json"), "utf8"));
      if (previous.version !== manifest.version) return;
      descriptor = { slug: previous.slug, examples: ["starter"] };
    } catch {
      return;
    }
  }
  const { slug, examples } = descriptor;
  if (typeof slug !== "string" || !/^[a-z][a-z0-9_]*$/.test(slug)) return;
  const name = slug === "blyxtorch" ? slug : "blyx-" + slug.replace(/_/g, "-");
  if (manifest.name !== name || !Array.isArray(examples) || !examples.includes("starter")) return;
  return { id: "RahulChaube." + name, label: manifest.displayName || name, description: manifest.version,
    root: path.join(extension.extensionPath, "starter"), slug, batch: examples.includes("batch"),
    window: examples.includes("window") };
}

async function findCompiler(configured) {
  if (configured) {
    if (!path.isAbsolute(configured)) throw new Error("Set the general CLI path to an absolute executable path in User Settings.");
    return configured;
  }
  const filename = process.platform === "win32" ? "blyxc.exe" : "blyxc";
  for (const value of (process.env.PATH || "").split(path.delimiter)) {
    const dir = value.replace(/^"|"$/g, "");
    if (!path.isAbsolute(dir)) continue;
    const candidate = path.join(dir, filename);
    try {
      await fs.access(candidate, constants.X_OK);
      if ((await fs.stat(candidate)).isFile()) return candidate;
    } catch {
      // Keep looking when an executable is absent or inaccessible in a PATH directory.
    }
  }
  throw new Error("Install the general Blyx CLI and native toolchain, or set Blyx › General CLI Path in User Settings.");
}

function firstDifference(expected, actual) {
  const ref = expected.replace(/\r\n/g, "\n").split("\n");
  const got = actual.replace(/\r\n/g, "\n").split("\n");
  for (let i = 0; i < Math.max(ref.length, got.length); i++) {
    if (ref[i] !== got[i]) {
      let column = 0;
      if (ref[i] !== undefined && got[i] !== undefined) {
        while (column < Math.min(ref[i].length, got[i].length) && ref[i][column] === got[i][column]) column++;
      }
      const start = Math.max(0, column - 60);
      const display = line => line === undefined ? "[end of output]" : JSON.stringify(line.slice(start, column + 120));
      return `Line ${i + 1}, column ${column + 1}\nExpected ${display(ref[i])}\nReceived ${display(got[i])}`;
    }
  }
}

async function runProject(compiler, cwd, source, signal) {
  const options = { shell: false, windowsHide: true, encoding: "utf8", maxBuffer: 4 * 1024 * 1024, signal };
  const version = await execute(compiler, ["--version"], { ...options, cwd, timeout: 10000 });
  if (!/^blyxc \d+\.\d+\.\d+(?:[-+][\w.-]+)?$/.test(version.stdout.trim())) {
    throw new Error("Project imports require the general blyxc CLI with native-run. Select it in Blyx › General CLI Path.");
  }
  let command = "native-run";
  try {
    const result = await execute(compiler, ["--capabilities"], { ...options, cwd, timeout: 10000 });
    if (JSON.parse(result.stdout).projectRun === true) command = "project-run";
  } catch (error) {
    // Older releases report unknown options with exit 2. Errors from actual
    // programs must never trigger a second execution with another backend.
    if (error.code !== 2) throw error;
  }
  return execute(compiler, [command, source], { ...options, cwd, timeout: 120000 });
}

async function runExample(framework, kind, compiler, signal) {
  if (kind !== "starter" && !(kind === "batch" && framework.batch) && !(kind === "window" && framework.window)) {
    throw new Error("This example is unavailable.");
  }
  const prefix = kind === "starter" ? "" : path.join("vendor", framework.slug);
  const source = path.join(prefix, kind === "starter" ? "main.blyx" : kind + "_example.blyx");
  const expectedFile = path.join(prefix, kind === "starter" ? "expected.txt" : kind + "_example.expected.txt");
  const temp = await fs.mkdtemp(path.join(os.tmpdir(), "Blyx framework "));
  try {
    const project = path.join(temp, "project");
    await fs.cp(framework.root, project, { recursive: true });
    const expected = await fs.readFile(path.join(project, expectedFile), "utf8");
    const { stdout, stderr } = await runProject(compiler, project, source, signal);
    return { stdout, stderr, difference: firstDifference(expected, stdout) };
  } finally {
    await fs.rm(temp, { recursive: true, force: true, maxRetries: 5, retryDelay: 250 });
  }
}

function registerFrameworkCommand(vscode, context, output) {
  context.subscriptions.push(vscode.commands.registerCommand("blyx.runFrameworkExample", async requestedId => {
    if (!vscode.workspace.isTrusted) return vscode.window.showInformationMessage("Open a trusted workspace to run a framework example.");
    try {
      const frameworks = (await Promise.all(vscode.extensions.all.map(installedFramework)))
        .filter(Boolean).sort((a, b) => a.label.localeCompare(b.label));
      if (!frameworks.length) return vscode.window.showInformationMessage("Install an individual Blyx framework editor to run its packaged examples.");
      const framework = requestedId
        ? frameworks.find(item => item.id === requestedId)
        : await vscode.window.showQuickPick(frameworks, { placeHolder: "Choose an installed Blyx framework", matchOnDescription: true });
      if (!framework) {
        if (requestedId) await vscode.window.showInformationMessage("Install the individual Blyx framework editor to run its packaged examples.");
        return;
      }
      const examples = [{ label: "Starter example", id: "starter" }];
      if (framework.batch) examples.push({ label: "Batch example", id: "batch" });
      if (framework.window) examples.push({ label: "Window example", id: "window" });
      const selected = examples.length === 1 ? examples[0] : await vscode.window.showQuickPick(examples, { title: framework.label });
      if (!selected) return;
      const configured = vscode.workspace.getConfiguration("blyx").inspect("generalCliPath")?.globalValue;
      const compiler = await findCompiler(configured);
      await vscode.window.withProgress({ location: vscode.ProgressLocation.Notification, cancellable: true,
        title: framework.label + " · " + selected.label }, async (_, token) => {
        const controller = new AbortController();
        const listener = token.onCancellationRequested(() => controller.abort());
        if (token.isCancellationRequested) controller.abort();
        try {
          const result = await runExample(framework, selected.id, compiler, controller.signal);
          output.clear();
          output.appendLine(framework.label + " " + framework.description + " · " + selected.label);
          output.append(result.stdout);
          if (result.stderr) output.appendLine("\nCompiler diagnostics\n" + result.stderr);
          output.appendLine("\n" + (result.difference || "Output matches the packaged expectation."));
          output.show(true);
          if (result.difference) await vscode.window.showWarningMessage("Example output differed. See the first difference in the Blyx output channel.");
        } finally { listener.dispose(); }
      });
    } catch (error) {
      if (error.name === "AbortError") return;
      let message = error.stderr?.trim() || error.message;
      if (error.code === "ENOENT") message = "The configured executable or a required example file could not be opened. " + message;
      if (error.killed) message = "The example exceeded the two-minute limit. " + message;
      output.appendLine(message);
      output.show(true);
      await vscode.window.showErrorMessage("Could not run the framework example. See the Blyx output channel.");
    }
  }));
}

module.exports = { installedFramework, findCompiler, firstDifference, runProject, runExample, registerFrameworkCommand };
