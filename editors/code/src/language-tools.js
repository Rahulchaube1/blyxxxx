const { spawn } = require("node:child_process");
const { findCompiler } = require("./frameworks");

// The same Content-Length transport used by other LSP editors. Keep the
// interpreter available when the installed host predates the language server.
class LanguageClient {
  constructor(executable, onNotification) {
    this.child = spawn(executable, ["lsp"], { shell: false, windowsHide: true, stdio: ["pipe","pipe","ignore"] });
    this.buffer = Buffer.alloc(0);
    this.next = 0;
    this.pending = new Map();
    this.closed = false;
    this.child.stdout.on("data", data => {
      try {
        this.buffer = Buffer.concat([this.buffer, data]);
        for (;;) {
          const end = this.buffer.indexOf("\r\n\r\n");
          if (end < 0) {
            if (this.buffer.length > 8192) throw Error("Invalid language server header");
            break;
          }
          const length = Number(/^Content-Length:\s*(\d+)\s*$/im.exec(this.buffer.toString("ascii",0,end))?.[1]);
          if (!Number.isSafeInteger(length) || length < 0 || length > 16 * 1024 * 1024) throw Error("Invalid language server frame");
          if (this.buffer.length < end + 4 + length) break;
          const msg = JSON.parse(this.buffer.toString("utf8",end+4,end+4+length));
          this.buffer = this.buffer.subarray(end+4+length);
          const reply = this.pending.get(msg.id);
          if (reply) {
            this.pending.delete(msg.id);
            if (msg.error) reply.reject(Error(msg.error.message)); else reply.resolve(msg.result);
          } else if (msg.method) onNotification(msg);
        }
      } catch (error) { this.dispose(error); }
    });
    this.child.on("error", error => this.dispose(error));
    this.child.on("exit", () => this.dispose(Error("Blyx language server exited")));
    this.child.stdin.on("error", error => this.dispose(error));
  }
  send(message) {
    if (this.closed) throw Error("Blyx language server is unavailable");
    const body = Buffer.from(JSON.stringify({ jsonrpc: "2.0", ...message }));
    this.child.stdin.write(Buffer.concat([Buffer.from("Content-Length: " + body.length + "\r\n\r\n"), body]));
  }
  request(method, params) {
    const id = ++this.next;
    return new Promise((resolve,reject) => {
      this.pending.set(id, { resolve,reject });
      try { this.send({ id, method, params }); } catch(error) { this.pending.delete(id); reject(error); }
    });
  }
  dispose(error = Error("Blyx language server stopped")) {
    if (this.closed) return;
    this.closed = true;
    for (const job of this.pending.values()) job.reject(error);
    this.pending.clear();
    this.child.kill();
  }
}

function registerLanguageTools(v, context, diagnostics, output) {
  const documentId = d => ({ uri:d.uri.toString() });
  const supported = d => d.languageId === "blyx" && d.uri.scheme === "file";
  const compiler = () => findCompiler(v.workspace.getConfiguration("blyx").inspect("generalCliPath")?.globalValue);
  const range = r => new v.Range(r.start.line,r.start.character,r.end.line,r.end.character);
  const selector = {language:"blyx",scheme:"file"};
  const active = new Map();
  let client,ready=false;
  function open(d) {
    if (!ready || client.closed || !supported(d)) return;
    const id=d.uri.toString();
    active.set(id,d.version);
    client.send({method:"textDocument/didOpen",params:{textDocument:{uri:id,version:d.version,languageId:"blyx",text:d.getText()}}});
  }
  async function start() {
    if (!v.workspace.isTrusted || client && !client.closed) return;
    try {
      client = new LanguageClient(await compiler(), msg => {
        if (msg.method !== "textDocument/publishDiagnostics") return;
        const p=msg.params;
        if (typeof p.version === "number" && active.get(p.uri) !== p.version) return;
        diagnostics.set(v.Uri.parse(p.uri),p.diagnostics.map(d => {
          const result = new v.Diagnostic(range(d.range),d.message,v.DiagnosticSeverity.Error);
          result.source=d.source;result.code=d.code;return result;
        }));
      });
      const folders=(v.workspace.workspaceFolders || []).filter(f=>f.uri.scheme==="file")
        .map(f=>({uri:f.uri.toString(),name:f.name}));
      const timer=setTimeout(()=>client.dispose(Error("Blyx language server did not initialize")),8000);
      try {
        await client.request("initialize",{processId:process.pid,rootUri:folders[0]?.uri ?? null,workspaceFolders:folders,
          capabilities:{general:{positionEncodings:["utf-16"]}}});
      } finally {clearTimeout(timer);}
      ready=true;client.send({method:"initialized",params:{}});
      for(const doc of v.workspace.textDocuments)open(doc);
    } catch(error) {ready=false;output.appendLine("Blyx language service: " + error.message);}
  }
  const handles=d=>Boolean(ready && !client?.closed && active.has(d.uri.toString()));
  const params=(d,pos)=>({textDocument:documentId(d),position:{line:pos.line,character:pos.character}});
  context.subscriptions.push(
    v.languages.registerHoverProvider(selector,{async provideHover(d,pos) {
      if(!handles(d))return; const r=await client.request("textDocument/hover",params(d,pos)); if(!r)return;
      const text=new v.MarkdownString(); text.appendCodeblock(r.contents.value,"blyx"); return new v.Hover(text,range(r.range));
    }}),
    v.languages.registerDefinitionProvider(selector,{async provideDefinition(d,pos) {
      if(!handles(d))return; const r=await client.request("textDocument/definition",params(d,pos));
      if(r)return new v.Location(v.Uri.parse(r.uri),range(r.range));
    }}),
    v.languages.registerRenameProvider(selector,{
      async prepareRename(d,pos) {
        if(!handles(d))return; const r=await client.request("textDocument/prepareRename",params(d,pos));
        if(!r)throw Error("Choose a Blyx function, parameter or local binding.");
        return {range:range(r.range),placeholder:r.placeholder};
      },
      async provideRenameEdits(d,pos,newName) {
        if(!handles(d))return; const r=await client.request("textDocument/rename",{...params(d,pos),newName});
        if(!r)return;const edits=new v.WorkspaceEdit();
        for(const [uri,changes] of Object.entries(r.changes))for(const change of changes)edits.replace(v.Uri.parse(uri),range(change.range),change.newText);
        return edits;
      }
    }),
    v.workspace.onDidOpenTextDocument(open),
    v.workspace.onDidChangeTextDocument(({document:d})=>{
      if(!handles(d))return;active.set(d.uri.toString(),d.version);
      client.send({method:"textDocument/didChange",params:{textDocument:{...documentId(d),version:d.version},contentChanges:[{text:d.getText()}]}});
    }),
    v.workspace.onDidCloseTextDocument(d=>{
      if(!handles(d))return;active.delete(d.uri.toString());client.send({method:"textDocument/didClose",params:{textDocument:documentId(d)}});
    }),
    v.workspace.onDidGrantWorkspaceTrust(start),
    {dispose(){ready=false;active.clear();client?.dispose();}},
    v.debug.registerDebugAdapterDescriptorFactory("blyx",{async createDebugAdapterDescriptor(){
      if(!v.workspace.isTrusted)throw Error("Open a trusted workspace to debug a program.");
      return new v.DebugAdapterExecutable(await compiler(),["dap"]);
    }}),
    v.debug.registerDebugConfigurationProvider("blyx",{async resolveDebugConfiguration(folder,config){
      if(!v.workspace.isTrusted){v.window.showInformationMessage("Open a trusted workspace to debug Blyx.");return;}
      const doc=v.window.activeTextEditor?.document;
      if(!config.type && doc && supported(doc) && folder)config={type:"blyx",request:"launch",name:"Debug Blyx file",program:doc.uri.fsPath};
      if(!config.program)return;
      if(doc?.isDirty && (config.program===doc.uri.fsPath || config.program==="${file}") && !await doc.save())return;
      return config;
    }}),
    v.commands.registerCommand("blyx.debug",async()=>{
      const doc=v.window.activeTextEditor?.document;
      if(!doc || !supported(doc) || !v.workspace.isTrusted)return v.window.showInformationMessage("Open a saved Blyx file in a trusted folder to debug.");
      if(doc.isDirty && !await doc.save())return;
      return v.debug.startDebugging(v.workspace.getWorkspaceFolder(doc.uri),{type:"blyx",request:"launch",name:"Debug Blyx file",program:doc.uri.fsPath,stopOnEntry:true});
    })
  );
  void start();
  return { handles };
}
module.exports={LanguageClient,registerLanguageTools};
