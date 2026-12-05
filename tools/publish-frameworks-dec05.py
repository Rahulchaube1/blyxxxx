"""Publish the December 4 and 5 updates to existing Blyx Marketplace listings."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import runpy
import time

provider = runpy.run_path(str(Path(__file__).with_name("publish-frameworks-dec03.py")))
shared = provider["SHARED"]
releases = {
    "framework-editors-2026.12.03": "3e04143d2bb605e9859da9a9a29559b2cbc62830d816c420b7269fec40319ea7",
    "framework-editors-2026.12.04": "6b056523c7ed6e5351420709b98a5e2bb792f1f4bc080f43a913a4db74b09f37",
    "framework-editors-2026.12.05": "b7b77294d716c6a896ce0a89ad711cc154c3af6f7af165f69648c6fcac90240f",
}
workflow = "Rahulchaube1/blyxxxx/.github/workflows/publish-frameworks-dec05.yml@refs/heads/blyx-main"


def release_records(folder, download):
    manifests = json.loads(shared["LOCK"].read_bytes())
    previous = None
    groups = []
    for tag, checksum in releases.items():
        expected = {"sha256sums": checksum, "packages": 217}
        if previous:
            expected["previousRelease"] = previous
        if manifests[tag] != expected:
            raise ValueError("Unexpected release lock for " + tag)
        base, files = shared["release_files"](tag)
        directory = folder / tag
        directory.mkdir(exist_ok=True, parents=True)

        def check(item):
            filename, digest = item
            name, version = filename.removesuffix(".vsix").rsplit("-", 1)
            stage = directory / filename
            # The first edition is a checksum prerequisite, never an upload.
            if previous:
                data = shared["read"](base + filename) if download and not stage.exists() else stage.read_bytes()
                if provider["check_archive"](filename, data, digest) != (name, version):
                    raise ValueError("Release identity differs: " + filename)
                if download and not stage.exists():
                    stage.write_bytes(data)
            return name, (version, digest, stage)

        with ThreadPoolExecutor(max_workers=6) as executor:
            records = dict(executor.map(check, files.items()))
        if len(records) != 217 or (groups and records.keys() != groups[0].keys()):
            raise ValueError("The release package identifiers differ between editions")
        groups.append(records)
        previous = tag
    return groups


def next_updates(groups):
    catalog = provider["publisher_catalog"]()

    def inspect(name):
        row = catalog.get(name)
        if not row:
            return name, None
        public = {item["version"]: item for item in row["versions"]
                  if (item.get("targetPlatform") or "universal") == "universal"}
        for index, records in enumerate(groups):
            version, checksum, _ = records[name]
            item = public.get(version)
            if item:
                if shared["digest"](shared["read"](item["assetUri"] + "/" + shared["VSIX"])) != checksum:
                    raise ValueError("Marketplace serves different bytes for " + name + " " + version)
            elif index == 0 or any(tuple(map(int, v.split("."))) > tuple(map(int, version.split("."))) for v in public):
                return name, None
            else:
                return name, records[name]
        return name, None

    with ThreadPoolExecutor(max_workers=5) as executor:
        return {name: record for name, record in executor.map(inspect, sorted(groups[0])) if record}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("prepare", "publish"))
    parser.add_argument("folder", type=Path)
    args = parser.parse_args()
    credentials = {k: os.environ.pop(k, "") for k in ("ACTIONS_ID_TOKEN_REQUEST_TOKEN", "ACTIONS_ID_TOKEN_REQUEST_URL")}
    if args.mode == "publish" and (os.environ.get("GITHUB_WORKFLOW_REF") != workflow
                                   or os.environ.get("GITHUB_REPOSITORY") != provider["REPOSITORY"]
                                   or os.environ.get("GITHUB_EVENT_NAME") not in ("workflow_dispatch", "workflow_run")
                                   or not all(credentials.values())):
        raise SystemExit("Publish through the named release workflow.")
    groups = release_records(args.folder, args.mode == "prepare")
    available = next_updates(groups)
    print(f"{len(available)} existing Marketplace listings have an eligible update.", flush=True)
    if args.mode == "prepare":
        if "GITHUB_OUTPUT" in os.environ:
            with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
                print("ready=" + ("true" if available else "false"), file=output)
        return

    bundle = args.folder.parent
    safe = ("PATH", "HOME", "TMPDIR", "LANG", "CI", "GITHUB_ACTIONS", "GITHUB_REPOSITORY", "GITHUB_RUN_ID")
    env = {k: os.environ[k] for k in safe if k in os.environ}
    env.update(credentials)
    submitted = set()
    # The registry can index the prerequisite while other listings are uploading.
    # A later invocation recovers editions still under provider review.
    for scan in range(4):
        for name, record in available.items():
            key = (name, record[0])
            if key in submitted:
                continue
            result = provider["submit"](name, record, bundle/"node", bundle/"client/node_modules/@vscode/vsce/vsce", env)
            if result == "creation-limit":
                raise SystemExit("Microsoft classified an existing listing as a creation: " + name)
            submitted.add(key)
            if result == "duplicate":
                print("Microsoft already received", name, record[0], flush=True)
        if not submitted or scan == 3:
            break
        time.sleep(25)
        available = next_updates(groups)
        if not available:
            break


if __name__ == "__main__":
    main()
