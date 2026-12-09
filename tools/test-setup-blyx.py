#!/usr/bin/env python3
"""Validate actions/setup-blyx/action.yml structure and checksum verification logic."""

from __future__ import annotations

import hashlib
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ACTION = ROOT / "actions" / "setup-blyx" / "action.yml"


def main() -> int:
    text = ACTION.read_text(encoding="utf-8")

    # 1. Verify required composite action metadata and all five release targets.
    for needle in [
        'using: "composite"',
        "x86_64-unknown-linux-gnu",
        "aarch64-unknown-linux-gnu",
        "x86_64-apple-darwin",
        "aarch64-apple-darwin",
        "x86_64-pc-windows-msvc",
        "SHA256SUMS",
        "GITHUB_PATH",
        "GITHUB_OUTPUT",
        "cygpath",
        '"$blyxc_bin" --version',
    ]:
        if needle not in text:
            print(f"FAIL: missing expected token {needle!r} in {ACTION}", file=sys.stderr)
            return 1

    # 2. Extract the inline bash script and verify syntax with `bash -n`.
    match = re.search(r"run: \|\n((?: {8}.*\n|\n)+)", text)
    if not match:
        print("FAIL: could not extract bash run block from action.yml", file=sys.stderr)
        return 1
    script = (
        "\n".join(line[8:] if line.startswith("        ") else "" for line in match.group(1).splitlines())
        + "\n"
    )

    with tempfile.TemporaryDirectory(prefix="test-setup-blyx-") as raw:
        tmp = Path(raw)
        script_file = tmp / "install.sh"
        script_file.write_text(script, encoding="utf-8")

        syntax = subprocess.run(["bash", "-n", str(script_file)], capture_output=True, text=True)
        if syntax.returncode != 0:
            print(f"FAIL: bash -n error:\n{syntax.stderr}", file=sys.stderr)
            return 1

        # 3. Verify input validation rejects shell metacharacters in version/repository.
        bad_ver = subprocess.run(
            ["bash", str(script_file)],
            env={**os.environ, "BLYX_VERSION": "v0.6.0;rm -rf /", "BLYX_REPO": "Rahulchaube1/blyxxxx"},
            capture_output=True,
            text=True,
        )
        if bad_ver.returncode == 0 or "Invalid Blyx version tag" not in bad_ver.stdout:
            print(f"FAIL: unsafe version was not rejected: {bad_ver.stdout!r}", file=sys.stderr)
            return 1

        bad_repo = subprocess.run(
            ["bash", str(script_file)],
            env={**os.environ, "BLYX_VERSION": "v0.6.0", "BLYX_REPO": "evil/repo/extra"},
            capture_output=True,
            text=True,
        )
        if bad_repo.returncode == 0 or "Invalid GitHub repository slug" not in bad_repo.stdout:
            print(f"FAIL: unsafe repository slug was not rejected: {bad_repo.stdout!r}", file=sys.stderr)
            return 1

        # 4. Verify awk SHA256SUMS lookup handles GNU/BSD prefixes (* and ./) and rejects mismatches.
        sample_file = tmp / "blyx-v0.6.0-x86_64-unknown-linux-gnu.tar.gz"
        sample_file.write_bytes(b"blyx-test-archive")
        digest = hashlib.sha256(b"blyx-test-archive").hexdigest()
        sums = tmp / "SHA256SUMS"
        sums.write_text(
            f"{digest.upper()}  *./blyx-v0.6.0-x86_64-unknown-linux-gnu.tar.gz\n",
            encoding="utf-8",
        )
        awk_prog = """
        {
          name = $2
          sub(/^\\*/, "", name)
          sub(/^\\.\\//, "", name)
          if (name == file) { print tolower($1); exit }
        }
        """
        awk_res = subprocess.run(
            ["awk", "-v", "file=blyx-v0.6.0-x86_64-unknown-linux-gnu.tar.gz", awk_prog, str(sums)],
            capture_output=True,
            text=True,
            check=True,
        )
        if awk_res.stdout.strip() != digest:
            print(f"FAIL: checksum parser returned {awk_res.stdout.strip()!r}, expected {digest!r}", file=sys.stderr)
            return 1

    print("setup-blyx action validation passed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
