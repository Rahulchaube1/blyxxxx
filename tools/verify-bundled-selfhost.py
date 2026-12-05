"""Rebuild the companion shipped with the hosted Blyx CLI from its released seed."""
from hashlib import sha256
from io import BytesIO
from pathlib import Path
import sys
import tarfile
import tempfile
from urllib.request import urlopen
import zipfile
import subprocess

ROOT = Path(__file__).resolve().parents[1]
SEEDS = {
    "linux": ("linux-x86_64", ".tar.gz", "b32125428e372ce74f492e852985789f3683bf40519dc0d33dd18c66d45bf618"),
    "win32": ("windows-x86_64", ".zip", "3ba25bd4b31b4992cce0cc9b52d20e090ce5e1f4c9699d8f27b1421adc944790"),
}

def main():
    target, extension, digest = SEEDS[sys.platform]
    url = "https://github.com/Blyx-lang-space/blyx-direct/releases/download/v0.6.0/"
    filename = f"blyxc-direct-{target}{extension}"
    with urlopen(url + filename, timeout=90) as stream:
        archive = stream.read()
    if sha256(archive).hexdigest() != digest:
        raise ValueError("Bootstrap seed archive checksum differs from the 0.6.0 release")
    exe = "blyxc.exe" if sys.platform == "win32" else "blyxc"
    if extension == ".zip":
        with zipfile.ZipFile(BytesIO(archive)) as package:
            seed_bytes = package.read(exe)
    else:
        with tarfile.open(fileobj=BytesIO(archive), mode="r:gz") as package:
            seed_bytes = package.extractfile(exe).read()
    with tempfile.TemporaryDirectory() as name:
        temp = Path(name)
        seed = temp / exe
        seed.write_bytes(seed_bytes)
        seed.chmod(0o755)
        check = ROOT / "tools"
        subprocess.run([sys.executable, check / "test-self-host.py", seed, "--package-dir", temp / "rebuilt"], check=True)
        compiler = temp / "rebuilt" / exe
        embedded = ROOT / "compiler/blyxc/bootstrap/prebuilt" / (target + ".bin")
        if compiler.read_bytes() != embedded.read_bytes():
            raise ValueError("Rebuilt compiler differs from the Cargo and binary distribution component")
        subprocess.run([sys.executable, check / "test-direct-full.py", compiler], check=True)
        subprocess.run([sys.executable, check / "benchmarks/native-language-050/verify.py", compiler], check=True)
        print(f"{target} verified against its fixed point: {sha256(compiler.read_bytes()).hexdigest()}")

if __name__ == "__main__":
    main()
