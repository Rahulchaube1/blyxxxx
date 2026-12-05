"""Run one generated ELF on x86-64 CPU profiles with and without AVX2/FMA."""
from pathlib import Path
import subprocess
import sys
import tempfile

def main():
    driver = Path(sys.argv[1]).resolve()
    with tempfile.TemporaryDirectory() as temp:
        root = Path(temp)
        src, binary = root / "vectors.blyx", root / "vectors"
        src.write_text(
            "fn main() { let a = [" + ",".join(str(i) + ".0" for i in range(1, 20)) + "];"
            "let b = vec_scale(a, 2.0); println!(sum(a)); println!(dot(a, b));"
            "println!(squared_distance(a, b)); println!(sum(vec_sub(vec_add(a,b), b)));"
            "println!(cosine_similarity([5e-324],[-1e300]));"
            "let c=cosine_similarity([1.0,0.0,0.0,0.0,1e-16,0.0,0.0,0.0,1.0],"
            "[1.0,0.0,0.0,0.0,1.0,0.0,0.0,0.0,-1.0]); println!(c > 4e-17 && c < 4.1e-17); }\n",
            encoding="utf-8",
        )
        subprocess.run([driver, "build", "--backend", "direct", src, "-o", binary], check=True)
        expected = "190\n4940\n2470\n190\n-1\ntrue\n"
        for cpu in ["Nehalem", "Haswell"]:
            run = subprocess.run(["qemu-x86_64", "-cpu", cpu, binary], capture_output=True, text=True, check=True)
            if run.stdout != expected:
                raise ValueError(f"{cpu} produced {run.stdout!r}, expected {expected!r}")
            print(f"{cpu}: all six numerical results matched")

if __name__ == "__main__":
    main()
