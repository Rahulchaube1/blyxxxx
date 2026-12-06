const { findCompiler, runProject } = require("./frameworks");

// Read the same comment and literal forms as the lexer. Text inside a nested
// block comment or a quoted string cannot select an external toolchain.
function* sourceTokens(source) {
  const tokens = /\/\/[^\r\n]*|\/\*|"(?:\\[\s\S]|[^"\\])*(?:"|$)|'(?:\\[\s\S]|[^'\\])*(?:'|$)|[\p{L}\p{N}_]+|::|\S/gu;
  const comments = /\/\*|\*\//g;
  let token;
  while ((token = tokens.exec(source))) {
    if (token[0].startsWith("//")) continue;
    if (token[0] !== "/*") {
      yield token[0];
      continue;
    }
    comments.lastIndex = tokens.lastIndex;
    let depth = 1;
    while (depth > 0) {
      const marker = comments.exec(source);
      if (!marker) return;
      depth += marker[0] === "/*" ? 1 : -1;
    }
    tokens.lastIndex = comments.lastIndex;
  }
}

function usesModules(source) {
  const tokens = sourceTokens(source);
  for (const token of tokens) {
    if (token !== "use") continue;
    if (tokens.next().value !== "std" || tokens.next().value !== "::") return true;
    const module = tokens.next().value;
    if (!["rt", "unicode", "csv", "json"].includes(module) || tokens.next().value !== ";") return true;
  }
  return false;
}

async function runProjectDocument(vscode, output, doc) {
  const folder = doc.uri.scheme === "file" ? vscode.workspace.getWorkspaceFolder(doc.uri) : undefined;
  if (!vscode.workspace.isTrusted || folder?.uri.scheme !== "file") {
    return vscode.window.showInformationMessage("Open the saved program in a trusted workspace folder to run its imports.");
  }
  if (doc.isDirty && !await doc.save()) return;
  const controller = new AbortController();
  try {
    const configured = vscode.workspace.getConfiguration("blyx").inspect("generalCliPath")?.globalValue;
    const compiler = await findCompiler(configured);
    await vscode.window.withProgress({ location: vscode.ProgressLocation.Notification, cancellable: true,
      title: "Running " + vscode.workspace.asRelativePath(doc.uri) }, async (_, token) => {
      const listener = token.onCancellationRequested(() => controller.abort());
      if (token.isCancellationRequested) controller.abort();
      try {
        const result = await runProject(compiler, folder.uri.fsPath, doc.uri.fsPath, controller.signal);
        output.clear();
        output.append(result.stdout);
        if (result.stderr) output.appendLine(result.stderr.trimEnd());
        output.show(true);
      } finally { listener.dispose(); }
    });
  } catch (error) {
    if (controller.signal.aborted) return;
    if (error.stdout) output.append(error.stdout);
    output.appendLine(error.stderr?.trimEnd() || error.message);
    output.show(true);
    await vscode.window.showErrorMessage("The Blyx project could not run. See the Blyx output channel.");
  }
}

module.exports = { usesModules, runProjectDocument };
