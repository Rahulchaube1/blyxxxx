"""Run the editor navigation and native integration test in an isolated VS Code profile."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time

parser=argparse.ArgumentParser()
parser.add_argument("code",type=Path,help="VS Code executable")
parser.add_argument("compiler",type=Path,help="new Blyx general compiler")
args=parser.parse_args()
repo=Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory(prefix="Blyx editor tests ",ignore_cleanup_errors=True) as temp:
    root=Path(temp)
    profile=root/"profile";settings=profile/"User";settings.mkdir(parents=True)
    (settings/"settings.json").write_text(json.dumps({"blyx.generalCliPath":str(args.compiler.resolve()),"window.restoreWindows":"none"}),encoding="utf8")
    project=root/"project";project.mkdir()
    (project/"main.blyx").write_text("use numbers;\nfn main() {\n    println!(plus(4));\n}\n",encoding="utf8")
    (project/"numbers.blyx").write_text("pub fn plus(n: i64) -> i64 { n + 1 }\n",encoding="utf8")
    cli=[str(args.code.resolve()),"--disable-extension","GitHub.copilot","--disable-extension","GitHub.copilot-chat","--skip-welcome","--skip-release-notes","--new-window","--wait","--disable-workspace-trust","--disable-updates","--disable-gpu",
         "--user-data-dir",str(profile),"--extensions-dir",str(root/"extensions"),
         f"--extensionDevelopmentPath={repo/'editors/code'}",f"--extensionTestsPath={repo/'tools/tests/project-tools-vscode.cjs'}",str(project)]
    env={k:v for k,v in os.environ.items() if not k.startswith("VSCODE_") and k!="ELECTRON_RUN_AS_NODE"}
    startup=None
    if os.name=="nt":
        startup=subprocess.STARTUPINFO()
        startup.dwFlags|=subprocess.STARTF_USESHOWWINDOW
        startup.wShowWindow=0
    run=subprocess.run(cli,env=env,capture_output=True,timeout=120,startupinfo=startup)
    if run.returncode or not (project/"desktop-tools-passed").exists():
        logs=[]
        for path in profile.rglob("*.log"):
            if "blyx" in path.name.lower():
                logs.append(path.name+"\n"+path.read_text(encoding="utf8",errors="replace")[-4000:])
        raise SystemExit((run.stdout+run.stderr).decode(errors="replace")[-1500:]+"\n"+"\n".join(logs))
    print("Real VS Code verified hover, module definition and multi-file rename, native build/run/rebuild and preservation after a failed build.")
