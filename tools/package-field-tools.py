"""Package tested Blyx field tools, their source, data and licenses for offline use."""
from argparse import ArgumentParser
import gzip
import hashlib
from io import BytesIO
from pathlib import Path
import tarfile
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo


ROOT=Path(__file__).resolve().parents[1]
SOURCE=ROOT/'examples/field-tools'


def zip_archive(path,files):
    with ZipFile(path,'w') as z:
        for name,content in sorted(files.items()):
            info=ZipInfo(name,(2026,12,6,0,0,0))
            info.compress_type=ZIP_DEFLATED
            info.external_attr=0o100644<<16
            z.writestr(info,content)


def tar_archive(path,files):
    with path.open('wb') as raw, gzip.GzipFile(filename='',mode='wb',fileobj=raw,mtime=0) as gz, tarfile.open(fileobj=gz,mode='w') as bundle:
        for name,content in sorted(files.items()):
            info=tarfile.TarInfo(name)
            info.size=len(content); info.mode=0o755 if name in ('telemetry','model-score') else 0o644
            bundle.addfile(info,BytesIO(content))


def main():
    p=ArgumentParser(description=__doc__)
    p.add_argument('--windows',required=True,type=Path,help='Directory containing both tested .exe files')
    p.add_argument('--linux',required=True,type=Path,help='Directory containing both tested Linux executables')
    p.add_argument('--output',type=Path,required=True)
    args=p.parse_args()
    files={f.name:f.read_bytes() for f in SOURCE.iterdir() if f.suffix in ('.blyx','.csv','.md')}
    files.update({name:(ROOT/name).read_bytes() for name in ('LICENSE-MIT','LICENSE-APACHE')})
    files['DATA.md']=(ROOT/'tools/benchmarks/iris-field-study/DATA.md').read_bytes()
    out=args.output; out.mkdir(parents=True,exist_ok=True)
    source=out/'blyx-field-tools-source.zip'
    windows=out/'blyx-field-tools-windows-x64.zip'; linux=out/'blyx-field-tools-linux-x64.tar.gz'
    zip_archive(source,files)
    win={name:(args.windows/name).read_bytes() for name in ('telemetry.exe','model-score.exe')}
    elf={name:(args.linux/name).read_bytes() for name in ('telemetry','model-score')}
    assert all(b.startswith(b'MZ') for b in win.values()) and all(b.startswith(b'\x7fELF') for b in elf.values())
    zip_archive(windows,{**files,**win}); tar_archive(linux,{**files,**elf})
    (out/'SHA256SUMS').write_text(''.join(hashlib.sha256(f.read_bytes()).hexdigest()+'  '+f.name+'\n' for f in (source,windows,linux)),encoding='ascii',newline='\n')


if __name__=='__main__':
    main()
