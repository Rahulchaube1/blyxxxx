"""Refresh website framework versions from a reviewed Blyx Nest registry checkout."""
import argparse
import hashlib
import json
from pathlib import Path
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
LIB = ROOT / "website" / "src" / "lib"


def snapshot(registry):
    releases = {}
    for directory in sorted((registry / "entries").iterdir()):
        metadata = max(directory.glob("*.json"), key=lambda f: tuple(map(int, f.stem.split("."))))
        record = json.loads(metadata.read_bytes())
        if record["kind"] != "framework":
            continue
        slug, version = record["slug"], record["version"]
        if slug != directory.name or version != metadata.stem:
            raise ValueError(f"Inconsistent release at {metadata}")
        archive = registry / "archives" / slug / (version + ".zip")
        if hashlib.sha256(archive.read_bytes()).hexdigest() != record["sha256"]:
            raise ValueError(f"Archive digest mismatch for {slug}@{version}")
        release = {k: record[k] for k in ("version", "commit", "repository", "module")}
        if "sourceDir" in record:
            release["sourceDir"] = record["sourceDir"]
        with ZipFile(archive) as files:
            check = f"vendor/{slug}/verify_install.blyx"
            if check in files.namelist():
                release["installCheck"] = check
            batch = f"vendor/{slug}/batch_example.blyx"
            expected = f"vendor/{slug}/batch_example.expected.txt"
            if batch in files.namelist() and expected in files.namelist():
                release["batchExample"] = {"source":batch, "expected":expected}
        releases[slug] = release
    packages = json.loads((LIB / "packages.json").read_bytes())["packages"]
    workbench = json.loads((LIB / "workbench.json").read_bytes())
    flightdeck = json.loads((LIB / "flightdeck.json").read_bytes())
    expected = {p["slug"] for p in packages if p["category"] == "framework"}
    expected.update(p["slug"] for p in workbench if p["kind"] == "framework")
    expected.update("fd_" + p["slug"].replace("-", "_") for p in flightdeck)
    missing = expected - releases.keys()
    if missing:
        raise ValueError("Frameworks missing from Nest: " + ", ".join(sorted(missing)))
    return releases


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("registry", type=Path)
    args = parser.parse_args()
    releases = snapshot(args.registry.resolve())
    output = LIB / "nest-frameworks.json"
    output.write_text(json.dumps(releases, indent=2, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")
    print(f"Exported {len(releases)} checksum-verified Nest framework records.")
    libraries = []
    covered = {p['slug'] for p in json.loads((LIB/'packages.json').read_bytes())['packages']}
    covered.update(p['slug'] for p in json.loads((LIB/'workbench.json').read_bytes()))
    for folder in sorted((args.registry/'entries').iterdir()):
        if folder.name in covered or folder.name in releases:
            continue
        latest = max(folder.glob('*.json'), key=lambda file: tuple(map(int, file.stem.split('.'))))
        record = json.loads(latest.read_bytes())
        if record['kind'] != 'library':
            raise ValueError('Unrecognized package category: ' + folder.name)
        libraries.append({key:record[key] for key in ('slug','title','description','version','repository','commit')})
    (LIB/'registry-libraries.json').write_text(json.dumps(libraries, indent=2, ensure_ascii=False)+'\n', encoding='utf8', newline='\n')
