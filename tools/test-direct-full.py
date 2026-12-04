"""Exercise Blyx Direct's native IEEE-754 f64, AVX2+FMA SIMD vectors, std::rt timers, and PE cross-builds."""
import argparse
import math
import os
from pathlib import Path
import struct
import subprocess
import tempfile


ROOT = Path(__file__).resolve().parents[1]


def validate_pe(pe: bytes):
    assert pe[:2] == b"MZ"
    pe_off = struct.unpack_from("<I", pe, 60)[0]
    assert pe[pe_off:pe_off + 4] == b"PE\x00\x00"
    num_sec = struct.unpack_from("<H", pe, pe_off + 6)[0]
    opt_size = struct.unpack_from("<H", pe, pe_off + 20)[0]
    opt_off = pe_off + 24
    imp_rva, _ = struct.unpack_from("<II", pe, opt_off + 112 + 8)
    sec_off = opt_off + opt_size
    sections = []
    for i in range(num_sec):
        vsize, rva, raw, ptr = struct.unpack_from("<IIII", pe, sec_off + i * 40 + 8)
        sections.append((vsize, rva, raw, ptr))

    def rva_to_off(rva):
        for vsize, srva, raw, ptr in sections:
            if srva <= rva < srva + max(vsize, raw):
                return ptr + (rva - srva)
        raise AssertionError(f"Unmapped RVA {rva:#x}")

    off = rva_to_off(imp_rva)
    imports = set()
    while True:
        ilt, _, _, name_rva, iat = struct.unpack_from("<IIIII", pe, off)
        off += 20
        if ilt == 0 and name_rva == 0 and iat == 0:
            break
        dll_off = rva_to_off(name_rva)
        dll_name = pe[dll_off:pe.index(b"\x00", dll_off)].decode()
        ilt_off = rva_to_off(ilt)
        iat_off = rva_to_off(iat)
        idx = 0
        while True:
            t_ilt = struct.unpack_from("<Q", pe, ilt_off + idx * 8)[0]
            t_iat = struct.unpack_from("<Q", pe, iat_off + idx * 8)[0]
            assert t_ilt == t_iat
            if t_ilt == 0:
                break
            hn_off = rva_to_off(t_ilt)
            fn_name = pe[hn_off + 2:pe.index(b"\x00", hn_off + 2)].decode()
            imports.add(f"{dll_name}!{fn_name}")
            idx += 1
    for required in (
        "KERNEL32.dll!QueryPerformanceCounter",
        "KERNEL32.dll!QueryPerformanceFrequency",
        "KERNEL32.dll!Sleep",
        "KERNEL32.dll!VirtualAlloc",
        "SHELL32.dll!CommandLineToArgvW",
    ):
        assert required in imports, f"missing {required}"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("compiler", type=Path)
    compiler = parser.parse_args().compiler.resolve()
    env = {**os.environ, "PATH": ""}
    suffix = ".exe" if os.name == "nt" else ""

    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)

        def build_and_run(name, source):
            src = folder / (name + ".blyx")
            src.write_text(source, encoding="utf-8")
            exe = folder / (name + suffix)
            built = subprocess.run([compiler, "build", src, "-o", exe], env=env, capture_output=True, timeout=60)
            assert built.returncode == 0 and not built.stderr, (name, built.stderr.decode(errors="replace"))
            if os.name != "nt":
                exe.chmod(0o755)
            return subprocess.run([exe], env=env, capture_output=True, timeout=20)

        # 1. Real-world ML, numerics, and real-time examples
        for rel, expected in [
            ("examples/basic/timed-samples.blyx", b"15\ntrue\n"),
            ("examples/ml/nearest_centroid.blyx", b"5\n25\ntrue\n"),
            ("examples/ml/linear_fit.blyx", b"2\n10\n"),
            ("examples/ml/prediction_error.blyx", b"2\n"),
            ("examples/ml/threshold.blyx", b"positive\n"),
            ("examples/numerics/sensor_report.blyx", b"total: 123.5\nabove limit: 2\nno readings\n"),
            ("examples/numerics/smoothing.blyx", b"10\n12\n15\n"),
            ("examples/numerics/vector_peak.blyx", b"-1\n"),
            ("examples/numerics/weighted_mean.blyx", b"7.5\n"),
        ]:
            src = ROOT / rel
            exe = folder / (src.stem + suffix)
            built = subprocess.run([compiler, "build", src, "-o", exe], env=env, capture_output=True, timeout=60)
            assert built.returncode == 0, (rel, built.stderr.decode(errors="replace"))
            if os.name != "nt":
                exe.chmod(0o755)
            res = subprocess.run([exe], env=env, capture_output=True, timeout=20)
            assert (res.returncode, res.stdout.replace(b"\r\n", b"\n"), res.stderr) == (0, expected, b""), (rel, res)

        # 2. std::rt epoch-anchored clock + saturating deadline_wait contract
        res = build_and_run("rt_contract", """use std::rt;
fn main() {
    let start = clock_ns();
    sleep_us(2000);
    println!(deadline_wait(start) < 0);
    let target = clock_ns() + 2000000;
    let slack = deadline_wait(target);
    println!(slack <= 2000000);
    println!(clock_ns() >= target);
    println!(deadline_wait(-9223372036854775807 - 1));
    let mut mask = 1;
    mask |= 4; mask &= 5; mask ^= 3; mask <<= 2; mask >>= 1;
    println!(mask);
}
""")
        assert (res.returncode, res.stdout.replace(b"\r\n", b"\n")) == (
            0, b"true\ntrue\ntrue\n-9223372036854775808\n12\n"
        ), res

        # 3. IEEE-754 NaN/Inf, branch fusion, scientific notation, compound assignments
        res = build_and_run("ieee754", """fn main() {
    let nan = 0.0 / 0.0;
    let pinf = 1.0 / 0.0;
    let ninf = -1.0 / 0.0;
    println!(nan); println!(pinf); println!(ninf);
    println!(nan == nan); println!(nan != nan);
    println!(nan < 1.0); println!(nan <= 1.0); println!(nan > 1.0); println!(nan >= 1.0);
    println!(if nan < 1.0 { 1 } else { 0 });
    println!(if nan <= 1.0 { 1 } else { 0 });
    println!(if nan > 1.0 { 1 } else { 0 });
    println!(if nan >= 1.0 { 1 } else { 0 });
    let mut x = 1.5e-2;
    x += 0.035; println!(x);
    x *= -2.0; println!(x);
    x /= 0.5; println!(x);
    x -= -0.2; println!(x);
    println!(-x);
    println!(1e9);
    println!(3.141592653589);
}
""")
        expected_f64 = (
            "NaN\ninf\n-inf\nfalse\ntrue\nfalse\nfalse\nfalse\nfalse\n"
            "0\n0\n0\n0\n0.05\n-0.1\n-0.2\n0\n-0\n1000000000\n3.141592653589\n"
        ).encode()
        assert (res.returncode, res.stdout.replace(b"\r\n", b"\n")) == (0, expected_f64), res

        # 4. AVX2+FMA SIMD vector kernels across boundary sizes + dynamic allocator growth
        lines = ["fn main() {"]
        exp_vals = []
        for n in (1, 3, 4, 5, 15, 16, 17, 33):
            a = [float(i + 1) * 0.25 for i in range(n)]
            b = [float(n - i) * 0.5 for i in range(n)]
            sa = "[" + ",".join(str(x) for x in a) + "]"
            sb = "[" + ",".join(str(x) for x in b) + "]"
            lines.append(f"{{ let a = {sa}; let b = {sb};")
            lines.append("println!(sum(a)); println!(dot(a, b)); println!(squared_distance(a, b));")
            lines.append("println!(vec_norm(a)); println!(cosine_similarity(a, b));")
            lines.append("let c = vec_add(a, b); let d = vec_sub(c, b); let e = vec_scale(d, 2.0);")
            lines.append("println!(sum(e)); println!(at(e, 0)); println!(vec_len(e)); }")
            s_a = sum(a)
            d_ab = sum(x * y for x, y in zip(a, b))
            sq = sum((x - y) ** 2 for x, y in zip(a, b))
            nm = math.sqrt(sum(x * x for x in a))
            cs = d_ab / (nm * math.sqrt(sum(y * y for y in b)))
            exp_vals.extend([s_a, d_ab, sq, nm, cs, 2.0 * s_a, 2.0 * a[0], float(n)])
        lines.append("""let mut acc = 0.0; let mut k = 0;
        while k < 2000 {
            let v = [k, k + 1, k + 2, k + 3, 0.5, 1.5, 2.5, 3.5];
            acc += sum(vec_scale(v, 0.5));
            k += 1;
        }
        println!(acc); }""")
        res = build_and_run("simd_all", "\n".join(lines))
        assert res.returncode == 0, res
        got = [float(x) for x in res.stdout.decode().splitlines()]
        exp_vals.append(sum(0.5 * (4 * k + 14.0) for k in range(2000)))
        assert len(got) == len(exp_vals)
        assert max(abs(g - e) / max(1.0, abs(e)) for g, e in zip(got, exp_vals)) < 1e-11

        # 5. Checked runtime traps (exit 4)
        for idx, code in enumerate([
            "fn main() { println!(at([1.0, 2.0], -1)); }",
            "fn main() { println!(at([1.0, 2.0], 2)); }",
            "fn main() { println!(dot([1.0, 2.0], [1.0])); }",
            "fn main() { println!(squared_distance([1.0], [1.0, 2.0])); }",
            "fn main() { let v = vec_add([1.0], []); println!(vec_len(v)); }",
            "fn main() { let v = vec_sub([1.0], []); println!(vec_len(v)); }",
            "fn main() { println!(cosine_similarity([], [])); }",
            "fn main() { println!(cosine_similarity([0.0, 0.0], [1.0, 2.0])); }",
            "use std::rt; fn main() { sleep_us(-1); }",
        ]):
            res = build_and_run(f"trap_{idx}", code)
            assert (res.returncode, res.stdout) == (4, b""), (code, res)

        # 6. Diagnostics
        for code, msg in [
            ("fn main() { println!(clock_ns()); }", "missing use std::rt"),
            ("fn main() { println!(1e); }", "expected exponent digits"),
            ("fn main() { println!(1.5 + 2); }", "type mismatch"),
        ]:
            chk = subprocess.run([compiler, "check"], input=code.encode(), env=env, capture_output=True, timeout=15)
            assert chk.returncode == 1 and not chk.stdout and msg.encode() in chk.stderr, (code, chk)

        # 7. Windows PE x86-64 cross-compilation structural check
        win_src = b"""// blyxc-target: windows-x86_64
use std::rt;
fn main() {
    let t = clock_ns();
    sleep_us(1000);
    let s = deadline_wait(t + 2000000);
    let v = vec_add([1.0, 2.0, 3.0, 4.0], [5.0, 6.0, 7.0, 8.0]);
    println!(dot(v, v)); println!(s);
}
"""
        pe_res = subprocess.run([compiler], input=win_src, env=env, capture_output=True, timeout=30)
        assert pe_res.returncode == 0 and not pe_res.stderr
        validate_pe(pe_res.stdout)

    print("PASS: 9 examples, std::rt contract, IEEE-754 f64, 8x8 SIMD kernels + 2000 dynamic vectors, 9 traps, 3 diagnostics, Windows PE")


if __name__ == "__main__":
    main()
