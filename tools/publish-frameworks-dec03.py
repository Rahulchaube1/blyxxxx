"""Publish the 217 universal editors in the 2026.12.03 Microsoft release."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timedelta, timezone
import json
import os
from pathlib import Path
import re
import runpy
import subprocess
import time


TAG = "framework-editors-2026.12.03"
CHECKSUM = "3e04143d2bb605e9859da9a9a29559b2cbc62830d816c420b7269fec40319ea7"
REPOSITORY = "Rahulchaube1/blyxxxx"
WORKFLOW = REPOSITORY + "/.github/workflows/publish-frameworks-dec03.yml@refs/heads/blyx-main"
PUBLISHER = "RahulChaube"
LIMIT = 6
WINDOW = timedelta(hours=12)
PRIORITY = ("blyx-workbench", "blyx-fd-adamw-step", "blyx-accessible-images",
            "blyx-alias-cutover", "blyx-backup-chain", "blyx-caption-review")
SHARED = runpy.run_path(str(Path(__file__).with_name("publish-checked-editors.py")))


def now():
    return datetime.now(timezone.utc)


def locked_release():
    locks = json.loads(SHARED["LOCK"].read_bytes())
    if locks.get(TAG) != {"sha256sums": CHECKSUM, "packages": 217}:
        raise ValueError("The release lock differs from the approved version.")
    return SHARED["release_files"](TAG)


def check_archive(filename, data, expected):
    if SHARED["digest"](data) != expected:
        raise ValueError("Unexpected archive checksum for " + filename)
    name, version, platform = SHARED["identity"](data)
    if platform != "universal" or filename != f"{name}-{version}.vsix":
        raise ValueError("Unrecognized archive identity for " + filename)
    return name, version


def collect_files(folder, download):
    base, files = locked_release()
    folder.mkdir(exist_ok=True, parents=True)

    def inspect(item):
        filename, expected = item
        path = folder / filename
        data = SHARED["read"](base + filename) if download and not path.exists() else path.read_bytes()
        name, version = check_archive(filename, data, expected)
        if download and not path.exists():
            path.write_bytes(data)
        return name, (version, expected, path)

    with ThreadPoolExecutor(max_workers=6) as pool:
        records = dict(pool.map(inspect, files.items()))
    if len(records) != len(files):
        raise ValueError("A Marketplace identifier appears twice in the release.")
    return records


def publisher_catalog():
    catalog = {}
    criteria = [{"filterType":18, "value":PUBLISHER},
                {"filterType":8, "value":"Microsoft.VisualStudio.Code"}]
    for page in range(1, 101):
        rows = SHARED["market_query"](criteria, page)
        for row in rows:
            name = row["extensionName"]
            if row["publisher"]["publisherName"].casefold() != PUBLISHER.casefold() or name in catalog:
                raise ValueError("Unrecognized or duplicate publisher listing.")
            catalog[name] = row
        if len(rows) < 100:
            return catalog
    raise ValueError("The Marketplace publisher inventory is incomplete.")


def recent_listings(catalog, checked_at):
    dates = []
    for row in catalog.values():
        match = re.fullmatch(r"(\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2})(?:\.(\d+))?Z", row["publishedDate"])
        if not match:
            raise ValueError("Marketplace returned an unexpected UTC timestamp.")
        micros = int(((match[2] or "") + "000000")[:6])
        date = datetime.strptime(match[1], "%Y-%m-%dT%H:%M:%S").replace(tzinfo=timezone.utc, microsecond=micros)
        dates.append(date)
    return sorted(date for date in dates if date >= checked_at - WINDOW)


def release_plan(records, catalog):
    creation, updates, installed, superseded = [], [], [], []

    def classify(name):
        version, checksum, _ = records[name]
        if name not in catalog:
            return name, creation
        versions = catalog[name]["versions"]
        exact = next((v for v in versions if v["version"] == version and
                      (v.get("targetPlatform") or "universal") == "universal"), None)
        if exact:
            url = exact["assetUri"] + "/" + SHARED["VSIX"]
            if SHARED["digest"](SHARED["read"](url)) != checksum:
                raise ValueError("The public Marketplace download differs for " + name)
            return name, installed
        if not versions:
            raise ValueError("Marketplace returned an existing listing without versions: " + name)
        if any(tuple(map(int, v["version"].split("."))) > tuple(map(int, version.split("."))) for v in versions):
            return name, superseded
        return name, updates

    with ThreadPoolExecutor(max_workers=6) as pool:
        for name, group in pool.map(classify, sorted(records)):
            group.append(name)
    creation.sort(key=lambda n: (PRIORITY.index(n) if n in PRIORITY else len(PRIORITY), n))
    return creation, updates, installed, superseded


def rejection(message):
    # Registry response bodies sometimes echo a URL or an authentication claim.
    # Emit only known operation names, status numbers and fixed descriptions.
    text = message.lower()
    operation = next((s for s in ("github actions oidc token request", "marketplace oidc token exchange")
                      if s in text), "publish request")
    match = re.search(r"(?:failed with|status(?:code)?\s*[:=]?|http(?: error)?)\s*([45]\d{2})\b", text)
    status = int(match[1]) if match else None
    reason, action = "unclassified rejection", "stop"
    if "maximum number of extensions that can be created" in text or "creation limit" in text:
        reason, action = "creation limit", "creation-limit"
    elif operation != "publish request" and any(s in text for s in ("already been used", "already used", "already redeemed", "replayed")):
        reason, action = "one-time OIDC credential was already exchanged", "transient"
    elif any(s in text for s in ("version already exists", "already published", "already been published")) or ("version" in text and "already exists" in text):
        reason, action = "version already received", "duplicate"
    elif status == 429 or any(s in text for s in ("too many requests", "rate limit", "rate-limit", "throttl")):
        reason, action = "provider rate limit", "throttled"
    elif operation != "publish request" and (status in (500, 502, 503, 504) or any(s in text for s in ("fetch failed", "econnreset", "timed out", "network error"))):
        reason, action = "transient OIDC request failure", "transient"
    elif status in (401, 403) or any(s in text for s in ("forbidden", "unauthoriz", "no matching policy", "permission denied")):
        reason = "publisher authorization denied"
    elif "already exists" in text:
        reason = "a Marketplace object already exists"
    elif "validat" in text:
        reason = "package validation failed"
    delay = re.search(r"retry[- ]after\s*[:=]?\s*(\d{1,6})(?:\s*(?:seconds?|s))?\b", text)
    return action, f"{operation}: {reason}" + (f" (HTTP {status})" if status else ""), int(delay[1]) if delay else None


def submit(name, record, node, cli, child_env):
    version, expected, path = record
    check_archive(path.name, path.read_bytes(), expected)
    for attempt in range(2):
        result = subprocess.run([str(node), str(cli), "publish", "--oidc", "--packagePath", str(path)],
                                capture_output=True, env=child_env)
        if not result.returncode:
            print("Submitted", name, version, expected, now().isoformat(), flush=True)
            return "accepted"
        action, details, delay = rejection((result.stdout + result.stderr).decode(errors="replace"))
        if action in ("creation-limit", "duplicate"):
            return action
        if delay is not None:
            print("Provider Retry-After in seconds:", delay, flush=True)
        if attempt == 0 and action == "transient" and (delay is None or delay <= 60):
            print("Retrying a failed credential request for", name, details, flush=True)
            time.sleep(max(delay or 0, 20))
            continue
        raise SystemExit(f"Microsoft stopped {name}: {details} (client exit {result.returncode}).")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("prepare", "plan", "publish"))
    parser.add_argument("folder", type=Path)
    parser.add_argument("--existing-only", action="store_true", help="Recover previously submitted batches without creating a listing.")
    args = parser.parse_args()
    request_vars = {k: os.environ.pop(k, "") for k in ("ACTIONS_ID_TOKEN_REQUEST_TOKEN", "ACTIONS_ID_TOKEN_REQUEST_URL")}
    if args.mode == "publish":
        if (not all(request_vars.values()) or os.environ.get("GITHUB_WORKFLOW_REF") != WORKFLOW or
                os.environ.get("GITHUB_REPOSITORY") != REPOSITORY or os.environ.get("GITHUB_EVENT_NAME") != "workflow_dispatch"):
            raise SystemExit("Use the release's named, manually dispatched GitHub workflow.")
    records = collect_files(args.folder, args.mode == "prepare")
    print(f"Checked {len(records)} archives against {TAG} and its pinned SHA256SUMS.", flush=True)
    catalog = publisher_catalog()
    additions, updates, installed, superseded = release_plan(records, catalog)
    recent = recent_listings(catalog, now())
    available = 0 if args.existing_only else max(0, LIMIT - len(recent))
    print(f"{len(installed)} exact public downloads, {len(updates)} updates, {len(additions)} new IDs, "
          f"{len(superseded)} newer store editions. {available} new listings allowed in this window.", flush=True)
    if recent:
        print("All current creations age out at", (recent[-1] + WINDOW).isoformat(), flush=True)
    print("New IDs selected:", ", ".join(additions[:available]) or "none", flush=True)
    if args.mode != "publish":
        return
    bundle = args.folder.parent
    node = bundle / "node"
    cli = bundle / "client/node_modules/@vscode/vsce/vsce"
    safe = ("PATH", "HOME", "TMPDIR", "LANG", "CI", "GITHUB_ACTIONS", "GITHUB_REPOSITORY", "GITHUB_RUN_ID")
    child_env = {k: os.environ[k] for k in safe if k in os.environ}
    child_env.update(request_vars)
    for name in additions[:available]:
        print("Creating", name, now().isoformat(), flush=True)
        status = submit(name, records[name], node, cli, child_env)
        if status != "accepted":
            print("Stopped new creations after Microsoft reported", status, "for", name, flush=True)
            break
    for name in updates:
        status = submit(name, records[name], node, cli, child_env)
        if status == "creation-limit":
            raise SystemExit("Microsoft classified an existing listing as a new creation: " + name)
        if status == "duplicate":
            print("Microsoft already received this version; check its public download:", name, flush=True)


if __name__ == "__main__":
    main()
