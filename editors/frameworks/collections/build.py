"""Build the Workbench and Flightdeck catalog editors from their published baselines."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import zipfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from build import ROOT, encoded, get, package_sources, sha, zip_files


def create(which, frameworks, output, vsce, packages=None):
    name = "blyx-" + which
    workbench = which == "workbench"
    if workbench:
        data = get("https://open-vsx.org/api/RahulChaube/blyx-workbench/0.1.0/file/RahulChaube.blyx-workbench-0.1.0.vsix")
        if sha(data) != "9a54a91e4802587663a904b80afb66bb09569c6cfaaf9bc018d8a102a26b73d0":
            raise ValueError("Workbench baseline differs from the release")
    else:
        data = (ROOT / "website/public/flightdeck/blyx-flightdeck-0.1.1.vsix").read_bytes()
    target = "0.4.0"
    files = zip_files(data, "extension/")
    package = json.loads(files["package.json"])
    source_catalog = json.loads(files["catalog.json"])
    if package["name"] != name or package["publisher"] != "RahulChaube":
        raise ValueError("Unexpected publisher or extension identity")
    libs = json.loads((ROOT / "website/src/lib/workbench.json").read_bytes())
    pins = {p["slug"]:p["version"] for p in libs if p["kind"]=="library"}
    for p in source_catalog:
        if workbench:
            p.update(nestSlug=p["slug"], source=f"packages/{p['slug']}/{p['slug']}.blyx",
                     guide=f"packages/{p['slug']}/README.md")
        else:
            stem = p["slug"].replace("-", "_")
            p.update(nestSlug="fd_"+stem, title=p["slug"], kind="framework", source=f"workflows/{stem}.blyx",
                     birdIcon=f"birds/{p['slug']}.png")
        slug = p["nestSlug"]
        if p["kind"] == "framework":
            row = frameworks[slug]
            sources = package_sources(row, packages)
            vendor = f"vendor/{slug}/"
            p["version"] = row["version"]
            p["editorId"] = "RahulChaube." + row["name"]
            p["batchExample"] = f"examples/{slug}/batch_example.blyx"
            p["expectedOutput"] = f"examples/{slug}/batch_example.expected.txt"
            files[p["source"]] = sources[vendor + row["module"] + ".blyx"]
            files[p["batchExample"]] = sources[vendor + "batch_example.blyx"]
            files[p["expectedOutput"]] = sources[vendor + "batch_example.expected.txt"]
            p["windowExample"] = f"examples/{slug}/window_example.blyx"
            p["windowOutput"] = f"examples/{slug}/window_example.expected.txt"
            files[p["windowExample"]] = sources[vendor + "window_example.blyx"]
            files[p["windowOutput"]] = sources[vendor + "window_example.expected.txt"]
        else:
            p["version"] = pins[slug]
        for key in ("source","guide","birdIcon"):
            if key in p and p[key] not in files:
                raise ValueError(f"Missing {name} {key}: {p[key]}")
    package["version"] = target
    language = "RahulChaube.blyx-language"
    dependencies = package.setdefault("extensionDependencies", [])
    if language.casefold() not in {dep.casefold() for dep in dependencies}:
        dependencies.append(language)
    prefix = "blyxWorkbench" if workbench else "blyxFlightdeck"
    label = package["displayName"]+": "
    package["contributes"]["commands"].extend([
        {"command":prefix+".copyInstall","title":label+"Copy versioned Nest install command"},
        {"command":prefix+".copyVerification","title":label+"Copy framework verification command"},
        {"command":prefix+".examples","title":label+"Explore framework examples"},
    ])
    files["package.json"] = encoded(package)
    files["catalog.json"] = encoded(source_catalog)
    files["extension.cjs"] = (HERE/"extension.cjs").read_bytes()
    readme = files["readme.md"].decode("utf-8-sig")
    title, _, rest = readme.partition("\n")
    section = f"""## Install and verify a selected package

Open **{label}Copy versioned Nest install command**, choose a package and paste the command into your terminal. Each entry carries its own Nest slug and release version. For a framework, **{label}Copy framework verification command** copies the check for a flat project using the general Blyx CLI. For a project created by `blyxc new`, run from its `src` directory. Existing offline source browsing remains available.
"""
    section += """
Choose **Explore framework examples** to open the actual batch or window program, see its expected output offline, or run the installed individual framework with Blyx Language 1.6.0. If an editor is missing, the command can open its exact extension search result.
"""
    files["readme.md"] = (title+"\n\n"+section+"\n"+rest.lstrip()).encode()
    output.mkdir(exist_ok=True,parents=True)
    product=output/f"{name}-{target}.vsix"
    with tempfile.TemporaryDirectory(dir=output) as tmp:
        stage=Path(tmp)
        for path, content in files.items():
            destination=stage/path
            destination.parent.mkdir(parents=True,exist_ok=True)
            destination.write_bytes(content)
        subprocess.run([vsce,"package","--no-dependencies","--out",product],cwd=stage,check=True,capture_output=True)
    with zipfile.ZipFile(product) as vsix:
        assert vsix.testzip() is None
        assert json.loads(vsix.read("extension/catalog.json"))==source_catalog
        assert json.loads(vsix.read("extension/package.json"))==package
        for entry in source_catalog:
            assert vsix.read("extension/"+entry["source"])==files[entry["source"]]
    print(name,target,len(source_catalog),"catalog sources and package pins verified",sha(product.read_bytes()))


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--vsce",required=True)
    parser.add_argument("--output",required=True,type=Path)
    parser.add_argument("--packages",type=Path,help="local verified Nest project roots")
    args=parser.parse_args()
    frameworks={p["slug"]:p for p in json.loads((HERE.parent/"catalog.json").read_bytes())}
    for which in ("workbench","flightdeck"):
        create(which,frameworks,args.output.resolve(),args.vsce,args.packages)
