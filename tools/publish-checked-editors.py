"""Publish only the packages pinned in the reviewed editor release lock."""

import argparse
import datetime as dt
import hashlib
import io
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import time
from urllib.error import HTTPError
from urllib.request import Request, urlopen
from xml.etree import ElementTree
import zipfile


LOCK = Path(__file__).resolve().parents[1] / "editors/frameworks/publish-lock.json"
PUBLISHER = "RahulChaube"
MARKET = "https://marketplace.visualstudio.com/_apis/public/gallery/extensionquery"
VSIX = "Microsoft.VisualStudio.Services.VSIXPackage"


def read(url, *, body=None, missing=False):
    headers = {"User-Agent":"Blyx-Editor-Release/1", "Accept":"application/json;api-version=7.1-preview.1"}
    if body is not None:
        headers["Content-Type"] = "application/json"
    request = Request(url, data=json.dumps(body).encode() if body is not None else None, headers=headers)
    for attempt in range(4):
        try:
            with urlopen(request, timeout=60) as response:
                return response.read()
        except HTTPError as error:
            if missing and error.code==404:
                return None
            if error.code not in (429,500,502,503,504) or attempt==3:
                raise
            retry=error.headers.get("Retry-After")
            if retry and (not retry.isdigit() or int(retry)>60):
                raise RuntimeError("Public registry throttled; retry at its announced time.") from error
            time.sleep(int(retry) if retry else 2**attempt)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def market_query(criteria, page=1):
    data = json.loads(read(MARKET, body={"filters":[{"criteria":criteria,"pageSize":100,"pageNumber":page}],"flags":131}))
    return data["results"][0]["extensions"]


def recent_creations():
    cutoff = dt.datetime.now(dt.timezone.utc) - dt.timedelta(hours=12)
    count = 0
    for page in range(1,100):
        rows=market_query([{"filterType":18,"value":PUBLISHER},{"filterType":8,"value":"Microsoft.VisualStudio.Code"}],page)
        for row in rows:
            raw=row["publishedDate"]
            if not raw.endswith("Z"):
                raise ValueError("Unexpected Marketplace publication timestamp")
            created=dt.datetime.strptime(raw[:19],"%Y-%m-%dT%H:%M:%S").replace(tzinfo=dt.timezone.utc)
            count += int(created>=cutoff)
        if len(rows)<100:
            return count
    raise RuntimeError("Publisher inventory too large to check the creation window")


def registry_state(registry, name, version, target):
    if registry=="open-vsx":
        base="https://open-vsx.org/api/"+PUBLISHER+"/"+name
        selected = read(base+"/"+target+"/"+version,missing=True)
        if selected:
            row=json.loads(selected)
            if not row.get("active",True):
                return True,None
            assert row["version"]==version and row["targetPlatform"]==target and row["name"]==name
            return True,row["files"]["download"]
        return bool(read(base,missing=True)),None
    entries=market_query([{"filterType":7,"value":PUBLISHER+"."+name}])
    if not entries:
        return False,None
    row,=entries
    assert row["extensionName"]==name and row["publisher"]["publisherName"].lower()==PUBLISHER.lower()
    for v in row["versions"]:
        if v["version"]==version and (v.get("targetPlatform") or "universal")==target:
            return True,v["assetUri"]+"/"+VSIX
    return True,None


def identity(data):
    with zipfile.ZipFile(io.BytesIO(data)) as package:
        if package.testzip():
            raise ValueError("Invalid archive CRC")
        meta=json.loads(package.read("extension/package.json"))
        node=ElementTree.fromstring(package.read("extension.vsixmanifest")).find(".//{*}Identity")
        assert node is not None
        assert (node.get("Publisher"),node.get("Id"),node.get("Version"))==(PUBLISHER,meta["name"],meta["version"])
        assert meta["publisher"]==PUBLISHER
        return meta["name"], meta["version"], node.get("TargetPlatform","universal")


def release_files(tag):
    locks=json.loads(LOCK.read_bytes())
    if tag not in locks:
        raise ValueError("This release has no reviewed checksum lock")
    base="https://github.com/Rahulchaube1/blyxxxx/releases/download/"+tag+"/"
    sums=read(base+"SHA256SUMS")
    if digest(sums)!=locks[tag]["sha256sums"]:
        raise ValueError("Release checksum manifest differs from the reviewed lock")
    files={}
    for line in sums.decode("ascii").splitlines():
        value, name=line.split(maxsplit=1)
        name=name.removeprefix("*")
        if not name.endswith(".vsix"):
            continue
        if not re.fullmatch(r"[a-z0-9][a-z0-9.-]*\.vsix",name) or not re.fullmatch("[0-9a-f]{64}",value) or name in files:
            raise ValueError("Invalid package or checksum in manifest")
        files[name]=value
    if len(files)!=locks[tag]["packages"]:
        raise ValueError("Incomplete VSIX set in release")
    return base,files


def previous_is_public(item, target, files):
    suffix = ("-" + target if target != "universal" else "") + ".vsix"
    filename = re.compile(re.escape(item) + r"-(\d+\.\d+\.\d+)" + re.escape(suffix))
    versions = [(match.group(1), checksum) for name, checksum in files.items()
                if (match := filename.fullmatch(name))]
    if len(versions) != 1:
        raise ValueError(f"Expected one previous release for {item} on {target}")
    version, checksum = versions[0]
    _, url = registry_state("marketplace", item, version, target)
    if not url:
        return False
    if digest(read(url)) != checksum:
        raise ValueError(f"Microsoft's previous package differs for {item} {version} on {target}")
    return True


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tag",choices=sorted(json.loads(LOCK.read_bytes())))
    parser.add_argument("registry",choices=["marketplace","open-vsx"])
    parser.add_argument("client")
    parser.add_argument("--dry-run",action="store_true")
    args=parser.parse_args()
    secret="VSCE_PAT" if args.registry=="marketplace" else "OVSX_PAT"
    if not args.dry_run and not os.environ.get(secret):
        raise SystemExit(secret+" is unavailable to the publishing job; configure this repository Actions secret and retry.")
    base,files=release_files(args.tag)
    previous_tag = json.loads(LOCK.read_bytes())[args.tag].get("previousRelease")
    previous = release_files(previous_tag)[1] if args.registry == "marketplace" and previous_tag else None
    remaining=max(0,6-recent_creations()) if args.registry=="marketplace" else len(files)
    existing=[]
    new=[]
    with tempfile.TemporaryDirectory(prefix="blyx-editor-") as tmp:
        for name,value in files.items():
            contents=read(base+name)
            if digest(contents)!=value:
                raise ValueError("GitHub asset checksum differs: "+name)
            item,version,target=identity(contents)
            suffix = ("-"+target if target!="universal" else "") + ".vsix"
            if name!=item+"-"+version+suffix:
                raise ValueError("Archive identity differs from filename: "+name)
            exists,public=registry_state(args.registry,item,version,target)
            if public:
                if digest(read(public))!=value:
                    raise ValueError("Registry returned different bytes for "+name)
                print("Verified current:",name,flush=True)
                continue
            if previous is not None and not previous_is_public(item, target, previous):
                print(f"Deferred {name} until its previous release is public on Microsoft.", flush=True)
                continue
            local=Path(tmp)/name
            local.write_bytes(contents)
            (existing if exists else new).append(local)
        permitted=existing+new[:remaining]
        print(f"{len(existing)} updates, {len(new)} new listings, {len(new[remaining:])} deferred for the creation window.",flush=True)
        if args.dry_run:
            return
        for p in permitted:
            args_cli=[args.client,"publish","--packagePath",str(p)] if args.registry=="marketplace" else [args.client,"publish",str(p)]
            # Only the intended client receives its own publisher credential.
            result=subprocess.run(args_cli,capture_output=True,env={k:v for k,v in os.environ.items()
                                  if k not in ("GH_TOKEN","GITHUB_TOKEN","VSCE_PAT","OVSX_PAT") or k==secret})
            if result.returncode:
                lines=(result.stdout+result.stderr).decode(errors="replace").lower()
                if any(s in lines for s in ("rate limit","rate-limit","too many requests","creation limit")):
                    raise SystemExit("Publisher rate-limited "+p.name+"; wait for the provider's cooldown before retrying.")
                if any(s in lines for s in ("401","403","unauthoriz","forbidden","access token","authentication")):
                    raise SystemExit("Publisher authentication or publish scope was rejected for "+p.name+".")
                raise SystemExit("Publisher rejected "+p.name+" (client exit "+str(result.returncode)+").")
            print("Submitted:",p.name,flush=True)


if __name__=="__main__":
    main()
