const vscode = require("vscode");
const catalog = require("./catalog.json");

exports.activate = context => {
  const flightdeck = context.extension.packageJSON.name === "blyx-flightdeck";
  const command = flightdeck ? "blyxFlightdeck" : "blyxWorkbench";

  async function choose(frameworksOnly = false) {
    const choices = catalog.filter(p => !frameworksOnly || p.kind === "framework").map(p => ({
      label: p.title, description: p.group, detail: p.description,
      ...(p.birdIcon ? { iconPath: vscode.Uri.joinPath(context.extensionUri, p.birdIcon) } : {}),
      entry: p
    }));
    return (await vscode.window.showQuickPick(choices, {
      title: context.extension.packageJSON.displayName,
      placeHolder: frameworksOnly ? "Choose a framework to verify" : "Find a package by task",
      matchOnDescription: true, matchOnDetail: true
    }))?.entry;
  }

  async function copy(entry, verify) {
    const text = verify ? "blyxc native-run vendor/" + entry.nestSlug + "/verify_install.blyx"
                        : "nest add " + entry.nestSlug + "@" + entry.version;
    await vscode.env.clipboard.writeText(text);
    await vscode.window.showInformationMessage("Copied: " + text);
  }

  async function open(relativePath) {
    const uri = vscode.Uri.joinPath(context.extensionUri, ...relativePath.split("/"));
    await vscode.window.showTextDocument(await vscode.workspace.openTextDocument(uri));
  }

  async function explore(entry) {
    const documents = {
      "Open batch example": entry.batchExample, "Open batch expected output": entry.expectedOutput,
      "Open window example": entry.windowExample, "Open window expected output": entry.windowOutput
    };
    const options = [...Object.keys(documents), "Run installed framework example"];
    const action = await vscode.window.showQuickPick(options, { title: entry.title });
    if (!action) return;
    if (documents[action]) return open(documents[action]);
    const language = "RahulChaube.blyx-language";
    const hasFramework = vscode.extensions.getExtension(entry.editorId);
    const tool = vscode.extensions.getExtension(language);
    if (hasFramework && tool) {
      await tool.activate();
      if ((await vscode.commands.getCommands(true)).includes("blyx.runFrameworkExample")) {
        return vscode.commands.executeCommand("blyx.runFrameworkExample", entry.editorId);
      }
    }
    const missing = hasFramework ? language : entry.editorId;
    const selected = await vscode.window.showInformationMessage("Install or update " + missing + " to run this example.", "Find editor");
    if (selected) return vscode.commands.executeCommand("workbench.extensions.search", "@id:" + missing);
  }

  context.subscriptions.push(
    vscode.commands.registerCommand(command + ".browse", async () => {
      const entry = await choose();
      if (!entry) return;
      if (flightdeck) return open(entry.source);
      const actions = ["Open Blyx source", "Read package guide", "Copy Nest install command"];
      if (entry.kind === "framework") actions.push("Copy installation-check command");
      const action = await vscode.window.showQuickPick(actions, { title: entry.title });
      if (action === actions[0]) return open(entry.source);
      if (action === actions[1]) return open(entry.guide);
      if (action === actions[2]) return copy(entry, false);
      if (action && action === actions[3]) return copy(entry, true);
    }),
    vscode.commands.registerCommand(command + ".copyInstall", async () => {
      const entry = await choose();
      if (entry) await copy(entry, false);
    }),
    vscode.commands.registerCommand(command + ".copyVerification", async () => {
      const entry = await choose(true);
      if (entry) await copy(entry, true);
    }),
    vscode.commands.registerCommand(command + ".examples", async () => {
      const entry = await choose(true);
      if (entry) await explore(entry);
    })
  );
};
