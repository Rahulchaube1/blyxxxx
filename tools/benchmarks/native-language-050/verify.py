"""Run the Blyx 0.5.0 self-hosted compiler on its native OS. Optionally repeat its bootstrap."""

import argparse
from decimal import Decimal, localcontext
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import random
import struct
import subprocess
import tempfile

from formatter import BLOB, DOT_BLOB, ROOT, emitted_formatter

SOURCE = ROOT / "compiler/blyxc/bootstrap/compiler.blyx"
HOST = "windows" if os.name == "nt" else "linux"
SUFFIX = ".exe" if os.name == "nt" else ""
SEED = {
    "windows": "a480f41fc063986a229e0706a88d0c72b5fb4fb45d2750e449e0d98fdf2683bd",
    "linux": "ef2c4bc37747732f00ba29e56ee77bfad509df4d67542f74b58816ff42b91f13",
}
ENV = {**os.environ, "PATH": ""}


def sha(data):
    return hashlib.sha256(data).hexdigest()


def image_imports(data):
    if data[:4] == b"\x7fELF":
        assert data[4:6] == b"\x02\x01"
        assert struct.unpack_from("<HH", data, 16) == (2, 62)
        start = struct.unpack_from("<Q", data, 32)[0]
        width, count = struct.unpack_from("<HH", data, 54)
        kinds = [
            struct.unpack_from("<I", data, start + i * width)[0] for i in range(count)
        ]
        assert 2 not in kinds and 3 not in kinds
        return {
            "format": "ELF64 x86-64",
            "program_header_types": kinds,
            "interpreter": None,
            "shared_libraries": [],
        }
    assert data[:2] == b"MZ"
    pe = struct.unpack_from("<I", data, 60)[0]
    assert data[pe : pe + 6] == b"PE\0\0\x64\x86"
    sections = struct.unpack_from("<H", data, pe + 6)[0]
    size = struct.unpack_from("<H", data, pe + 20)[0]
    optional = pe + 24
    assert struct.unpack_from("<H", data, optional)[0] == 0x20B
    directory = struct.unpack_from("<I", data, optional + 120)[0]
    section_table = optional + size
    ranges = [
        struct.unpack_from("<IIII", data, section_table + i * 40 + 8)
        for i in range(sections)
    ]

    def offset(rva):
        return next(
            raw + rva - address
            for virt, address, width, raw in ranges
            if address <= rva < address + max(virt, width)
        )

    def string(rva):
        start = offset(rva)
        return data[start : data.index(b"\0", start)].decode("ascii")

    dlls = {}
    i = offset(directory)
    while True:
        lookup, _, _, name, address = struct.unpack_from("<IIIII", data, i)
        if not any((lookup, name, address)):
            break
        name = string(name)
        funcs = []
        j = offset(lookup)
        while entry := struct.unpack_from("<Q", data, j)[0]:
            funcs.append(string(entry + 2))
            j += 8
        dlls[name] = funcs
        i += 20
    assert set(dlls) == {"KERNEL32.dll", "SHELL32.dll"}
    return {"format": "PE32+ x86-64", "dll_imports": dlls}


def decimal_cases():
    with localcontext() as ctx:
        ctx.prec = 1200
        two = Decimal(2)
        between = Decimal(1) + two**-53
        tiny = two**-1075
        max_bound = (two**53 - Decimal("0.5")) * two**971
        cases = [
            format(x, "f")
            for x in [
                between,
                between + Decimal("1e-60"),
                between - Decimal("1e-60"),
                tiny,
                tiny + Decimal("1e-1100"),
                tiny - Decimal("1e-1100"),
            ]
        ]
        cases.extend(str(int(max_bound) + delta) + ".0" for delta in (-1, 0, 1))
    cases += [
        "0.0",
        "-0.0",
        "0.1",
        "1e-20",
        "1e100",
        "1.7976931348623157e308",
        "1e309",
        "-1e309",
        "2.2250738585072014e-308",
        "5e-324",
        "-5e-324",
        "1e-400",
        "-1e-400",
        "0.84551240822557006",
        "9.999999999999998",
        "1.0000000000000002",
        "0.9999999999999999",
    ]
    rnd = random.Random(314111)
    for _ in range(512):
        n = struct.unpack("<d", rnd.getrandbits(64).to_bytes(8, "little"))[0]
        if math.isfinite(n):
            cases.append(repr(n))
    return cases


def run(exe, *args, data=b"", timeout=30):
    return subprocess.run(
        [exe, *args], input=data, capture_output=True, env=ENV, timeout=timeout
    )


def verify(compiler, seed, root):
    image = compiler.read_bytes()
    record = {
        "host": HOST + "-x86_64",
        "kernel": platform.release(),
        "empty_path": ENV["PATH"] == "",
        "source_sha256": sha(SOURCE.read_bytes()),
        "compiler_sha256": sha(image),
        "compiler_bytes": len(image),
        "image": image_imports(image),
    }
    version = run(compiler, "--version")
    assert version.returncode == 0 and version.stdout.strip() == b"blyxc direct 0.6.0"
    record["version_banner"] = version.stdout.decode().strip()
    assert emitted_formatter(compiler) == BLOB.read_bytes()
    record["formatter_sha256"] = sha(BLOB.read_bytes())
    assert emitted_formatter(compiler, b"BlyxCDOT") == DOT_BLOB.read_bytes()
    record["compensated_dot_sha256"] = sha(DOT_BLOB.read_bytes())

    def build(builder, src, exe):
        made = run(builder, "build", src, "-o", exe)
        assert made.returncode == 0 and not made.stderr, made.stderr.decode(
            errors="replace"
        )
        exe.chmod(0o755)
        return exe

    def execute(name, program, code=0):
        src = root / (name + ".blyx")
        src.write_bytes(program.encode())
        result = run(build(compiler, src, root / (name + SUFFIX)))
        assert result.returncode == code and not result.stderr, (name, result)
        return result.stdout.decode().splitlines()

    if seed:
        assert sha(seed.read_bytes()) == SEED[HOST]
        record["seed_sha256"] = SEED[HOST]
        prev = seed
        gens = []
        for n in range(1, 4):
            prev = build(prev, SOURCE, root / (f"stage{n}" + SUFFIX))
            code = prev.read_bytes()
            gens.append({"bytes": len(code), "sha256": sha(code)})
        assert gens[1] == gens[2] and prev.read_bytes() == image
        record["generations"] = gens
    result = execute(
        "native_examples",
        """use std::rt;
fn fib(n: i64) -> i64 { if n < 2 { n } else { fib(n-1)+fib(n-2) } }
fn main(){ let start=clock_ns(); println!(fib(20)); println!(dot([1.0,2.0,3.0,4.0],[4.0,3.0,2.0,1.0]));
    let after=clock_ns(); println!(after>=start); let target=after+1000000;
    deadline_wait(target); println!(clock_ns()>=target);
}""",
    )
    assert result == ["6765", "20", "true", "true"]
    record["scalar_vector_clock"] = result
    cases = decimal_cases()
    text = execute(
        "decimals", "fn main(){\n" + "\n".join(f"println!({s});" for s in cases) + "\n}"
    )
    assert len(text) == len(cases)
    for literal, shown in zip(cases, text):
        assert struct.pack("<d", float(literal)) == struct.pack("<d", float(shown)), (
            literal,
            shown,
        )
    exact = dict(zip(cases, text))
    assert exact["1e-20"] == "0." + "0" * 19 + "1" and exact["1e100"] == "1" + "0" * 100
    assert exact["5e-324"] == "0." + "0" * 323 + "5" and exact["-0.0"] == "-0"
    record["decimal_round_trips"] = len(cases)
    cos = execute(
        "cosine",
        """fn main(){
    println!(cosine_similarity([5e-324],[-1e300]));
    println!(cosine_similarity([1e200],[-1e200]));
    println!(cosine_similarity([1e-200],[-1e-200]));
    println!(cosine_similarity([1.7976931348623157e308,0.0],[0.0,5e-324]));
    println!(cosine_similarity([1.0,1e-16,1.0],[1.0,1.0,-1.0]));
}""",
    )
    assert cos[:4] == ["-1", "-1", "-1", "0"]
    assert math.isclose(float(cos[4]), 1e-16 / math.sqrt(6), rel_tol=1e-15)
    invalids = [
        "[],[]",
        "[0.0],[1.0]",
        "[1.0],[]",
        "[0.0/0.0],[1.0]",
        "[1.0],[-1.0/0.0]",
    ]
    invalids.append(
        "["
        + ",".join(["1.0"] * 16)
        + "], ["
        + ",".join(["1.0"] * 15 + ["0.0/0.0"])
        + "]"
    )
    for i, vecs in enumerate(invalids):
        assert (
            execute(
                f"bad_cos{i}",
                f"fn main() {{ println!(cosine_similarity({vecs})); }}",
                code=4,
            )
            == []
        )
    record["cosine_results"] = cos
    record["cosine_invalid_inputs"] = len(invalids)
    # The inputs span the checked scalar path, exact signed AVX reduction, fractional
    # compensated reduction and severe cancellation across vector lanes and scalar tails.
    pairs = []
    for n in (15, 16, 17, 31, 32, 33, 63, 64, 65):
        a = [float((i * 17) % 29 + 1) for i in range(n)]
        b = [v if i % 4 != 3 else -v for i, v in enumerate(a)]
        pairs.extend([(a, b), ([x / 7.1 for x in a], [x / 11.3 for x in b])])
    pairs.extend(
        [
            ([1.0, 1e-16, 1.0] * 16, [1.0, 1.0, -1.0] * 16),
            ([1e17, 1.0, 1e17, 0.0] * 12, [1.0, 1.0, -1.0, 1.0] * 12),
            ([1e200] * 17, [-1e200] * 17),
            ([5e-324] * 17, [-1e300] * 17),
        ]
    )

    def vector(values):
        return "[" + ",".join(map(repr, values)) + "]"

    shown = execute(
        "wide_cos",
        "fn main(){\n"
        + "\n".join(
            f"println!(cosine_similarity({vector(a)},{vector(b)}));" for a, b in pairs
        )
        + "\n}",
    )
    assert len(shown) == len(pairs)
    errors = []
    with localcontext() as context:
        context.prec = 120
        for (a, b), value in zip(pairs, shown):
            aa = list(map(Decimal.from_float, a))
            bb = list(map(Decimal.from_float, b))
            norm = (sum(x * x for x in aa) * sum(x * x for x in bb)).sqrt()
            expected = float(sum(x * y for x, y in zip(aa, bb)) / norm)
            actual = float(value)
            assert math.isclose(actual, expected, rel_tol=2e-15), (
                actual,
                expected,
                len(aa),
            )
            errors.append(
                abs(actual - expected) / abs(expected) if expected else abs(actual)
            )
    record["wide_cosine_cases"] = len(errors)
    record["max_relative_cosine_error"] = max(errors)
    return record


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("compiler", type=Path)
    p.add_argument("--seed", type=Path)
    p.add_argument("--record", type=Path)
    a = p.parse_args()
    with tempfile.TemporaryDirectory() as t:
        record = verify(
            a.compiler.resolve(), a.seed.resolve() if a.seed else None, Path(t)
        )
    result = json.dumps(record, indent=2) + "\n"
    if a.record:
        a.record.write_bytes(result.encode())
    print(result)
