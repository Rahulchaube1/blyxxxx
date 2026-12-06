"""Exercise the installed Blyx CLI, editor language protocol and live VM debugger."""
import argparse
import json
import os
from pathlib import Path
import queue
import subprocess
import tempfile
import threading

class Client:
    def __init__(self, command):
        self.process = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        self.incoming = queue.Queue()
        self.pending = []
        self.next = 0
        threading.Thread(target=self.read, daemon=True).start()

    def read(self):
        try:
            while True:
                headers = {}
                while True:
                    line = self.process.stdout.readline()
                    if not line:
                        raise EOFError("protocol stream closed")
                    if line == b"\r\n":
                        break
                    key, value = line.split(b":", 1)
                    headers[key.lower()] = value.strip()
                length = int(headers[b"content-length"])
                self.incoming.put(json.loads(self.process.stdout.read(length)))
        except Exception as error:
            self.incoming.put(error)

    def send(self, msg):
        body = json.dumps(msg, ensure_ascii=False).encode()
        self.process.stdin.write(f"Content-Length: {len(body)}\r\n\r\n".encode() + body)
        self.process.stdin.flush()

    def receive(self, matches):
        for index, msg in enumerate(self.pending):
            if matches(msg):
                return self.pending.pop(index)
        while True:
            msg = self.incoming.get(timeout=15)
            if isinstance(msg, Exception):
                raise msg
            if matches(msg):
                return msg
            self.pending.append(msg)

    def request(self, method, params, error=False):
        self.next += 1
        self.send({"jsonrpc":"2.0", "method":method, "params":params, "id":self.next})
        reply = self.receive(lambda m: m.get("id") == self.next)
        if error:
            return reply["error"]
        assert "error" not in reply, reply
        return reply["result"]

    def dap(self, command, args=None):
        self.next += 1
        self.send({"seq":self.next,"type":"request","command":command,"arguments":args or {}})
        reply = self.receive(lambda m: m.get("request_seq") == self.next)
        assert reply["success"], reply
        return reply["body"]

    def event(self, name):
        return self.receive(lambda m: m.get("event") == name)["body"]

    def close(self):
        self.process.stdin.close()
        try:
            assert self.process.wait(timeout=5) == 0, self.process.stderr.read().decode()
        finally:
            self.process.kill()

def language_server(cli, root):
    sibling = root / "numbers.blyx"
    sibling.write_text("pub fn scale(n: i64) -> i64 { n * 2 }\n", encoding="utf8")
    main = root / "main.blyx"
    source = ("use numbers;\nfn main() {\n    let x: i64 = 4;\n    {\n        let x = x + 1;\n"
              "        println!(x);\n    }\n    println!(\"😀\"); println!(scale(x));\n}\n")
    main.write_text(source, encoding="utf8")
    other = root / "unopened.blyx"
    other.write_text("use numbers;\nfn client() { scale(1); }\n", encoding="utf8")
    c = Client([cli,"lsp"])
    def note(method, params):
        c.send({"jsonrpc":"2.0","method":method,"params":params})
    doc = {"uri":main.as_uri()}
    def at(line, occurrence, last=False):
        s = source.splitlines()[line]
        offset = s.rindex(occurrence) if last else s.index(occurrence)
        return {"textDocument":doc, "position":{"line":line,"character":len(s[:offset].encode("utf-16-le"))//2}}
    try:
        caps = c.request("initialize", {"rootUri":root.as_uri(),"capabilities":{}})["capabilities"]
        assert caps["hoverProvider"] and caps["definitionProvider"] and caps["renameProvider"]
        note("initialized",{})
        note("textDocument/didOpen",{"textDocument":{**doc,"languageId":"blyx","version":1,"text":source}})
        report=c.receive(lambda m:m.get("method")=="textDocument/publishDiagnostics")["params"]
        assert not report["diagnostics"], report
        assert c.request("textDocument/hover",at(7,"scale"))["contents"]["value"]=="fn scale(n: i64) -> i64"
        dest=c.request("textDocument/definition",at(7,"scale"))
        assert dest["uri"]==sibling.as_uri() and dest["range"]["start"]=={"line":0,"character":7}, dest
        assert c.request("textDocument/definition",at(4,"x",True))["range"]["start"]["line"]==2
        assert c.request("textDocument/definition",at(5,"x"))["range"]["start"]["line"]==4
        assert c.request("textDocument/hover",at(7,"(x)")) is None
        assert c.request("textDocument/prepareRename",at(5,"x"))["placeholder"]=="x"
        changes=c.request("textDocument/rename",{**at(5,"x"),"newName":"inner"})["changes"]
        assert sorted(e["range"]["start"]["line"] for e in changes[main.as_uri()]) == [4,5]
        changes=c.request("textDocument/rename",{**at(7,"scale"),"newName":"double_value"})["changes"]
        assert set(changes)=={sibling.as_uri(),main.as_uri(),other.as_uri()}, changes
        assert c.request("textDocument/rename",{**at(5,"x"),"newName":"fn"},error=True)["code"]==-32602
        note("textDocument/didChange",{"textDocument":{**doc,"version":2},"contentChanges":[{"text":'fn main() { let = ; }'}]})
        report=c.receive(lambda m:m.get("method")=="textDocument/publishDiagnostics")["params"]
        assert report["version"]==2 and report["diagnostics"][0]["code"]=="E0001",report
        # The protocol uses UTF-16 units even where the CLI reports scalar columns.
        prefix = "/* 🐦 */ "
        note("textDocument/didChange", {"textDocument": {**doc, "version": 3},
             "contentChanges": [{"text": prefix + "strcut Point {}"}]})
        error = c.receive(lambda m: m.get("method") == "textDocument/publishDiagnostics")["params"]["diagnostics"][0]
        start = len(prefix.encode("utf-16-le")) // 2
        assert error["range"] == {"start": {"line": 0, "character": start},
                                  "end": {"line": 0, "character": start + 6}}, error
        assert "did you mean `struct`?" in error["message"], error
        note("textDocument/didChange", {"textDocument": {**doc, "version": 4},
             "contentChanges": [{"text": "fn main() {}\r\n\t/*🐦\r\nend"}]})
        error = c.receive(lambda m: m.get("method") == "textDocument/publishDiagnostics")["params"]["diagnostics"][0]
        assert error["code"] == "E0002" and error["range"] == {
            "start": {"line": 1, "character": 1}, "end": {"line": 2, "character": 3}}, error
        note("textDocument/didClose",{"textDocument":doc})
        assert c.receive(lambda m:m.get("method")=="textDocument/publishDiagnostics")["params"]["diagnostics"]==[]
        assert c.request("shutdown",None) is None
        note("exit",None)
    finally:
        c.close()

def debugger(cli,root):
    file=root/"step.blyx"
    file.write_text("fn plus(n: i64) -> i64 {\n    let y = n + 1;\n    return y;\n}\n"
                    "fn main() {\n    let a = 40;\n    let b = plus(a);\n    println!(b);\n}\n",encoding="utf8")
    c=Client([cli,"dap"])
    def frames():
        return c.dap("stackTrace",{"threadId":1})["stackFrames"]
    def values(frame):
        s=c.dap("scopes",{"frameId":frame["id"]})["scopes"][0]
        return {v["name"]:v["value"] for v in c.dap("variables",{"variablesReference":s["variablesReference"]})["variables"]}
    try:
        assert c.dap("initialize",{"linesStartAt1":True,"columnsStartAt1":True})["supportsConfigurationDoneRequest"]
        c.dap("launch",{"program":str(file)})
        c.event("initialized")
        bp=c.dap("setBreakpoints",{"source":{"path":str(file)},"breakpoints":[{"line":7},{"line":4}]})["breakpoints"]
        assert [b["verified"] for b in bp]==[True,False],bp
        c.dap("configurationDone")
        assert c.event("stopped")["reason"]=="breakpoint"
        f=frames()
        assert (f[0]["name"],f[0]["line"],values(f[0]))==("main",7,{"a":"40"})
        c.dap("stepIn",{"threadId":1});c.event("stopped")
        f=frames()
        assert [(s["name"],s["line"]) for s in f]==[("plus",2),("main",7)],f
        assert values(f[0])=={"n":"40"} and values(f[1])=={"a":"40"}
        c.dap("next",{"threadId":1});c.event("stopped")
        f=frames();assert f[0]["line"]==3 and values(f[0])=={"n":"40","y":"41"}
        c.dap("stepOut",{"threadId":1});c.event("stopped")
        f=frames();assert f[0]["line"]==8 and values(f[0])=={"a":"40","b":"41"}
        c.dap("continue",{"threadId":1})
        assert c.event("exited")["exitCode"]==0
        c.event("terminated")
        assert "".join(m["body"]["output"] for m in c.pending if m.get("event")=="output").strip()=="41"
        c.dap("disconnect")
    finally:
        c.close()

def projects(cli,root):
    def run(args,cwd=root,code=0):
        r=subprocess.run([cli,*args],cwd=cwd,capture_output=True,text=True,encoding="utf8",timeout=90)
        assert r.returncode==code,(args,r.returncode,r.stdout,r.stderr)
        return r
    run(["new","workshop"])
    project=root/"workshop"
    assert run(["run"],project).stdout.strip()=="Hello, Blyx!"
    run(["check"],project);run(["test"],project);run(["fmt","--check"],project)
    src=project/"main.blyx"
    src.write_text("pub fn twice(x: i64) -> i64 { x * 2 }\nfn main() {\nprintln!(twice(6));\n}\n",encoding="utf8")
    run(["fmt","--check"],project,1)
    run(["fmt"],project);run(["fmt","--check"],project)
    assert "    println!" in src.read_text(encoding="utf8")
    run(["doc"],project)
    assert "pub fn twice(x: i64) -> i64" in (project/"target/doc/index.md").read_text(encoding="utf8")
    run(["build","--backend","selfhost"],project)
    exe=project/("main.exe" if os.name=="nt" else "main")
    assert subprocess.check_output([exe],text=True).strip()=="12"
    # A program test that produces the wrong observable answer must fail the command.
    (project/"tests/smoke.expected.txt").write_text("0\n",encoding="utf8")
    assert "1 failed" in run(["test"],project,1).stdout
    src.write_text("fn main() { let = 9; }\n",encoding="utf8")
    diag=run(["check"],project,1).stderr
    assert "E0001" in diag and "^" in diag and "main.blyx:1:" in diag,diag
    assert "Invalid syntax" in run(["explain","E0001"]).stdout

def modules(cli, root):
    work = root / "modules"
    work.mkdir()
    empty_path = {**os.environ, "PATH": ""}
    def run(source, code=0):
        f=work/"main.blyx";f.write_text(source,encoding="utf8")
        r=subprocess.run([cli,"run",f],cwd=work,env=empty_path,capture_output=True,text=True,encoding="utf8",timeout=6)
        assert r.returncode==code,(r.returncode,r.stdout,r.stderr)
        return r
    (work/"a.blyx").write_text("fn helper() { 3 } pub fn left() { helper() }",encoding="utf8")
    (work/"b.blyx").write_text("fn helper() { 7 } pub fn right() { helper() }",encoding="utf8")
    assert run("use a; use b; fn main() { println!(left()+right()); }").stdout.strip()=="10"
    err=run("use a; fn main() { helper(); }",4)
    assert "unknown function 'helper'" in err.stderr and "rustc" not in err.stderr
    (work/"child.blyx").write_text("use a; pub fn child() { left() }",encoding="utf8")
    assert run("use child; fn main() { println!(child()); }").stdout.strip()=="3"
    assert "unknown function 'left'" in run("use child; fn main(){ left(); }",4).stderr
    (work/"dup.blyx").write_text("pub fn left() { 8 }",encoding="utf8")
    assert "duplicate imported" in run("use a; use dup; fn main() {}",1).stderr
    (work/"ab.blyx").write_text("use abc; pub fn val() { 8 }",encoding="utf8")
    (work/"abc.blyx").write_text("use ab; pub fn val2(){ 9 }",encoding="utf8")
    assert "cyclic import" in run("use ab; fn main() {}",1).stderr
    assert "division by zero" in run("use a; fn main() { println!(left()/0); }",4).stderr

def moments(cli, nest, registry, root):
    import functools
    import hashlib
    import http.server
    import shutil
    import zipfile
    data=json.loads((registry/"entries/moments/0.1.0.json").read_text(encoding="utf8"))
    archive=registry/"archives/moments/0.1.0.zip"
    assert hashlib.sha256(archive.read_bytes()).hexdigest()==data["sha256"]
    fixture=root/"registry"; metadata=fixture/"api/v1/packages";metadata.mkdir(parents=True)
    files=fixture/"files/moments";files.mkdir(parents=True);shutil.copy(archive,files/"0.1.0.zip")
    (metadata/"moments.json").write_text(json.dumps({**data,"latest":"0.1.0","versions":[data]}),encoding="utf8")
    class Quiet(http.server.SimpleHTTPRequestHandler):
        def log_message(self,*args):pass
    server=http.server.ThreadingHTTPServer(("127.0.0.1",0),functools.partial(Quiet,directory=str(fixture)))
    threading.Thread(target=server.serve_forever,daemon=True).start()
    try:
        bin=root/"bin";bin.mkdir();exe=bin/cli.name
        shutil.copy2(cli,exe);shutil.copy2(nest,bin/("nest.exe" if os.name=="nt" else "nest"))
        env={**os.environ,"PATH":"","BLYX_NEST_URL":f"http://127.0.0.1:{server.server_port}"}
        def run(args,cwd):
            result=subprocess.run([exe,*args],cwd=cwd,env=env,capture_output=True,text=True,encoding="utf8",timeout=30)
            assert result.returncode==0,(args,result.stdout,result.stderr)
            return result.stdout
        run(["new","moments-consumer"],root);project=root/"moments-consumer"
        run(["add","moments@0.1.0"],project)
        pin=json.loads((project/"nest.lock/moments.json").read_text(encoding="utf8"))
        assert pin["sha256"]==data["sha256"]
        with zipfile.ZipFile(archive) as bundle:
            (project/"main.blyx").write_bytes(bundle.read("main.blyx"))
            assert run(["run"],project).splitlines()==bundle.read("expected.txt").decode("utf8").splitlines()==["3","12","2"]
        run(["install"],project)
    finally:
        server.shutdown();server.server_close()

if __name__=="__main__":
    p=argparse.ArgumentParser()
    p.add_argument("cli",type=Path)
    p.add_argument("--nest",type=Path)
    p.add_argument("--registry",type=Path)
    args=p.parse_args()
    with tempfile.TemporaryDirectory(prefix="blyx tools α ") as tmp:
        root=Path(tmp).resolve();cli=args.cli.resolve()
        projects(cli,root)
        print("PASS project new, check, run, native build, output tests, format, API docs and indexed diagnostics",flush=True)
        modules(cli,root)
        print("PASS standalone module linker: collisions, private and transitive visibility, cycles and runtime errors",flush=True)
        if args.nest and args.registry:
            moments(cli,args.nest.resolve(),args.registry.resolve(),root)
            print("PASS blyx add moments@0.1.0, pinned release SHA-256, blyx install and archived results 3, 12, 2 with empty PATH",flush=True)
        language_server(cli,root)
        print("PASS framed LSP, UTF-16 hover/definition, shadowed binding and project-wide public rename, live syntax diagnostics",flush=True)
        debugger(cli,root)
        print("PASS live VM DAP line breakpoints, nested call stacks, variables, step in/over/out and program output",flush=True)
