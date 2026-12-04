"""Test a platform-matched native VSIX, optionally in an installed VS Code desktop."""

import argparse
import json
import os
import platform
import shutil
import subprocess
import tempfile
import zipfile
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]


def command(args, *, expected=0, env=None, cwd=None):
    run = subprocess.run(args, cwd=cwd, env=env, capture_output=True, timeout=90)
    if (run.returncode == 0) != (expected == 0):
        raise RuntimeError(f"{args} exited {run.returncode}: {(run.stdout + run.stderr).decode(errors='replace')}")
    return run.stdout.decode("utf-8").strip()


def native_checks(compiler, starters, workspace, version):
    clean = {**os.environ, "PATH": ""}
    assert command([compiler, "--version"], env=clean) == "blyxc direct " + version
    source = workspace / "input with spaces.blyx"
    shutil.copyfile(starters / "reading.blyx", source)
    output = workspace / ("native result.exe" if os.name == "nt" else "native result")
    command([compiler, "check", source], env=clean)
    command([compiler, "build", source, "-o", output], env=clean)
    assert command([output], env=clean) == "23 °C"
    original = output.read_bytes()
    command([compiler, "build", source, "-o", output], env=clean, expected=1)
    assert output.read_bytes() == original
    source.write_text("fn main() { println!(unknown); }\n", encoding="utf-8")
    command([compiler, "check", source], env=clean, expected=1)
    packed_output = workspace / ("decoded.exe" if os.name == "nt" else "decoded")
    packed_starter = starters / "packed-reading.blyx"
    command([compiler, "check", packed_starter], env=clean)
    command([compiler, "build", packed_starter, "-o", packed_output], env=clean)
    assert command([packed_output], env=clean).splitlines() == [
        "ready: true", "channel: 10", "reading: 300", "ready after toggle: false",
    ]
    policy_output = workspace / ("status policy.exe" if os.name == "nt" else "status policy")
    policy_starter = starters / "status-policy.blyx"
    command([compiler, "check", policy_starter], env=clean)
    command([compiler, "build", policy_starter, "-o", policy_output], env=clean)
    assert command([policy_output], env=clean).splitlines() == [
        "accept", "retry", "investigate", "retry budget exhausted",
    ]
    windows = starters / "range-windows.blyx"
    window_output = workspace / ("windows.exe" if os.name == "nt" else "windows")
    command([compiler, "check", windows], env=clean)
    command([compiler, "build", windows, "-o", window_output], env=clean)
    assert command([window_output], env=clean).splitlines() == [
        "0", "4", "8", "12", "9223372036854775807",
    ]
    counts = starters / "branch-count.blyx"
    counts_output = workspace / ("branch counts.exe" if os.name == "nt" else "branch counts")
    command([compiler, "check", counts], env=clean)
    command([compiler, "build", counts, "-o", counts_output], env=clean)
    assert command([counts_output], env=clean).splitlines() == ["3", "3", "2"]


def desktop_checks(cli, vsix, package, workspace, temp):
    profile = temp / "vscode-profile"
    extensions = temp / "vscode-extensions"
    common = [str(cli), "--user-data-dir", str(profile), "--extensions-dir", str(extensions)]
    command([*common, "--install-extension", str(vsix), "--force"])
    installed = command([*common, "--list-extensions", "--show-versions"])
    version = json.loads(package.read("extension/package.json"))["version"]
    assert "rahulchaube.blyx-direct@" + version in installed.lower().splitlines(), installed
    extension_path, = extensions.glob("rahulchaube.blyx-direct-*")
    native_checks(extension_path / "bin" / ("blyxc.exe" if os.name == "nt" else "blyxc"),
                  extension_path / "starter", workspace, version)
    shutil.copyfile(extension_path / "starter/reading.blyx", workspace / "reading.blyx")
    tasks = json.loads(package.read("extension/starter/.vscode/tasks.json"))
    tasks["inputs"] = [{"id": "blyxDirectOutput", "type": "command", "command": "blyx-test.outputName"}]
    (workspace / ".vscode").mkdir()
    (workspace / ".vscode/tasks.json").write_text(json.dumps(tasks), encoding="utf-8")
    test = ROOT / "tools/tests/direct-editor"
    desktop = cli.parent.parent / "Code.exe" if os.name == "nt" else cli.resolve().parent.parent / "code"
    launcher = [str(desktop), *common[1:]] if desktop.is_file() else [*common, "--wait"]
    output = command([*launcher, "--new-window", "--disable-workspace-trust", "--disable-updates",
                      "--disable-telemetry", "--skip-welcome", "--skip-release-notes",
                      f"--extensionDevelopmentPath={test}", f"--extensionTestsPath={test / 'tasks.cjs'}",
                      str(workspace)])
    assert (workspace / "editor-test-passed").is_file(), output


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("vsix", type=Path)
    parser.add_argument("--code", type=Path, help="also install in an isolated VS Code desktop profile and execute its tasks")
    args = parser.parse_args()
    if platform.machine().lower() not in ("amd64", "x86_64") or platform.system() not in ("Linux", "Windows"):
        parser.error("run on Windows x64 or Linux x64 with its matching VSIX")
    with tempfile.TemporaryDirectory(prefix="blyx editor ") as temp, zipfile.ZipFile(args.vsix) as package:
        root = Path(temp)
        workspace = root / "space in workspace"
        workspace.mkdir()
        if args.code:
            desktop_checks(args.code.resolve(), args.vsix.resolve(), package, workspace, root)
        else:
            compiler = "blyxc.exe" if os.name == "nt" else "blyxc"
            member = package.getinfo(f"extension/bin/{compiler}")
            binary = root / compiler
            binary.write_bytes(package.read(member))
            if os.name != "nt":
                assert member.create_system == 3 and member.external_attr >> 16 & 0o111 == 0o111
                binary.chmod(member.external_attr >> 16 & 0o777)
            for name in ("reading.blyx", "packed-reading.blyx", "status-policy.blyx", "range-windows.blyx", "branch-count.blyx"):
                (root / name).write_bytes(package.read(f"extension/starter/{name}"))
            version = json.loads(package.read("extension/package.json"))["version"]
            native_checks(binary, root, workspace, version)
    print("Passed native editor checks on", platform.system(), platform.machine())


if __name__ == "__main__":
    main()
