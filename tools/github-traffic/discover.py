"""Discover public Blyx project repositories from GitHub and the Blyx Nest registry."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import re
import tempfile
import time
from urllib.parse import urlsplit
from urllib.request import Request, urlopen
from urllib.error import HTTPError, URLError

from github_api import OWNER, GitHub, credential, valid_name


NEST = "https://nest.blyx-lang.space/api/v1/"
SAFE_SLUG = re.compile(r"[A-Za-z0-9_-]{1,100}\Z")
REVIEWED = {
    "blyxxxx": "Blyx language, compiler and website",
    "blyx-direct": "Self-hosted native Blyx compiler",
    "blyx-flightdeck": "Blyx training and inference workflow collection",
    "blyx-nest": "Official Blyx package registry",
    "blyx-nest-js": "JavaScript client SDK for Blyx Nest",
    "blyx-packages": "Installer and releases for native Blyx packages",
    "blyx-workbench": "Blyx Workbench framework and library distribution",
    "blyxbot": "Rule-based chatbot written in Blyx",
    "blyxtorch": "Machine learning framework implemented in Blyx",
    "blyxtorch-verification": "Independent reference tests for BlyxTorch",
    "homebrew-blyx": "Official Homebrew tap for Blyx",
    "language-blyx-grammar": "TextMate grammar for Blyx source",
    "scoop-blyx": "Blyx distribution for Scoop",
    "spokecast-blyxtorch": "Bike-share forecasting application written in Blyx with BlyxTorch",
}


def repository_name(url):
    if not isinstance(url, str):
        return None
    parts = urlsplit(url)
    path = parts.path.strip("/").split("/")
    if (parts.scheme != "https" or parts.netloc.lower() != "github.com" or
            len(path) != 2 or path[0].lower() != OWNER.lower() or parts.query or parts.fragment):
        return None
    name = path[1].removesuffix(".git")
    return name.lower() if valid_name(name) else None


def nest_json(path):
    for attempt in range(4):
        try:
            # A separate, anonymous request for static public package metadata.
            with urlopen(Request(NEST + path, headers={"User-Agent": "Blyx-project-inventory"}), timeout=25) as response:
                data = response.read(4_000_001)
            if len(data) > 4_000_000:
                raise ValueError("Oversized Nest response")
            return json.loads(data)
        except HTTPError as exc:
            if attempt == 3 or exc.code not in {429, 500, 502, 503, 504}:
                raise
            delay = int(exc.headers.get("Retry-After", 2 ** attempt))
            if delay > 90:
                raise
            time.sleep(delay)
        except (URLError, TimeoutError):
            if attempt == 3:
                raise
            time.sleep(2 ** attempt)


def registry_sources(previous, get=nest_json):
    index = get("index.json")
    if not isinstance(index, dict) or index.get("schema") != 1:
        raise ValueError("Invalid Nest catalog")
    entries = []
    for kind in ("packages", "tools"):
        records = index[kind]
        if not isinstance(records, list) or not records:
            raise ValueError("Incomplete Nest catalog")
        for item in records:
            slug, latest = item["slug"], item["latest"]
            if not SAFE_SLUG.fullmatch(slug) or not isinstance(latest, str) or not latest:
                raise ValueError("Invalid Nest catalog entry")
            entries.append((kind + "/" + slug, latest))
    if len({key for key, _ in entries}) != len(entries):
        raise ValueError("Duplicate Nest catalog entry")

    def resolve(entry):
        key, version = entry
        old = previous.get(key, {})
        if (old.get("version") == version and isinstance(old.get("repositories"), list)
                and all(valid_name(n) for n in old["repositories"])):
            return key, old
        document = get(key + ".json")
        if document.get("slug") != key.split("/")[1] or document.get("latest") != version:
            raise ValueError("Inconsistent Nest metadata for " + key)
        releases = document.get("versions") if key.startswith("packages/") else [document]
        if not isinstance(releases, list) or not releases:
            raise ValueError("Missing Nest release metadata for " + key)
        names = set()
        for release in releases:
            url = release.get("repository")
            if not isinstance(url, str) or not url:
                raise ValueError("Missing Nest source for " + key)
            name = repository_name(url)
            if name:
                names.add(name)
        return key, {"version": version, "repositories": sorted(names)}

    # Separate public CDN. GitHub API pagination stays sequential.
    with ThreadPoolExecutor(max_workers=6) as pool:
        return dict(pool.map(resolve, entries))


def account_repositories(client):
    result = {}
    for page in range(1, 101):
        path = f"/users/{OWNER}/repos?type=owner&sort=full_name&direction=asc&per_page=100&page={page}"
        batch = client.get(path)
        if not isinstance(batch, list) or len(batch) > 100:
            raise ValueError("Invalid GitHub catalog")
        for row in batch:
            name = row["name"]
            if (not valid_name(name) or row.get("private") is not False or row.get("visibility") != "public" or
                    row["owner"]["login"].lower() != OWNER.lower() or
                    row["full_name"].lower() != f"{OWNER}/{name}".lower()):
                continue
            result[name.lower()] = row
        if len(batch) < 100:
            return result
    raise ValueError("Unexpected GitHub pagination limit")


def select(rows, sources):
    evidence = {}
    for key, value in sources.items():
        for name in value["repositories"]:
            evidence.setdefault(name.lower(), []).append(key)
    found = []
    for name, repo in sorted(rows.items()):
        if repo.get("fork") is not False:
            continue
        listed = sorted(evidence.get(name, []))
        reason = REVIEWED.get(name)
        if not listed and not reason:
            # Require an ecosystem topic and an explicit product identity for future unregistered tools.
            topics = set(repo.get("topics") or [])
            description = repo.get("description") or ""
            focused = re.search(r"\b(?:for|in|using|with)\s+(?:the\s+)?blyx(?:torch)?\b|\bblyx(?:torch)?\s+(?:compiler|framework|runtime|sdk|library)\b",
                                description, re.IGNORECASE)
            project_name = re.search(r"(?:^|[-_])blyx(?:torch)?(?:[-_]|$)", name)
            implemented = re.search(r"\b(?:written|implemented|built|developed)\s+(?:entirely\s+)?(?:in|with)\s+blyx(?:torch)?\b",
                                    description, re.IGNORECASE)
            if not (implemented or (focused and (project_name or topics.intersection({"blyx", "blyx-language", "blyxtorch"})))):
                continue
            reason = "Explicit Blyx project description"
        entry = {key: repo.get(key) for key in ("id", "name", "full_name", "default_branch", "private",
                 "visibility", "fork", "archived", "disabled", "description", "stargazers_count", "forks_count")}
        entry.update(owner=OWNER, nest=listed, evidence=reason or "Blyx Nest source repository")
        found.append(entry)
    return found


def save(path, obj):
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile("w", dir=path.parent, encoding="utf-8", delete=False, newline="\n") as fp:
        json.dump(obj, fp, indent=2, ensure_ascii=False)
        fp.write("\n")
        temp = fp.name
    os.replace(temp, path)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--cache", type=Path, help="reuse previously resolved registry records from this inventory")
    parser.add_argument("--auth", choices=("env", "git", "anonymous"), default="env")
    args = parser.parse_args()
    cache = args.cache or args.output
    previous = json.loads(cache.read_text(encoding="utf-8")) if cache.is_file() else {}
    stamp = datetime.now(timezone.utc).isoformat()
    client = GitHub(credential(args.auth) if args.auth != "anonymous" else None, time.monotonic() + 300, public_catalog=True)
    try:
        rows = account_repositories(client)
    finally:
        client.close()
    sources = registry_sources(previous.get("registry_sources", {}))
    records = select(rows, sources)
    save(args.output, {"schema": 1, "owner": OWNER, "observed_at": stamp,
                       "public_owner_repositories": len(rows), "registry_sources": sources, "repositories": records})
    print(f"Discovered {len(records)} Blyx repositories among {len(rows)} public repositories.")


if __name__ == "__main__":
    main()
