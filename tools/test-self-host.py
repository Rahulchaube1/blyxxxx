"""Check a seed against two generations of Blyx machine code and run black-box cases."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import shutil
import sys
import tempfile

SOURCE = Path(__file__).resolve().parents[1] / "compiler/blyxc/bootstrap/compiler.blyx"

def run(binary, data, env):
    return subprocess.run([str(binary)], input=data, capture_output=True, env=env, timeout=120)

def compile_with(binary, data, path, env):
    result = run(binary, data, env)
    if result.returncode:
        raise RuntimeError(f"{binary.name}: {result.returncode}: {result.stderr.decode(errors='replace')}")
    path.write_bytes(result.stdout)
    path.chmod(0o755)
    return result.stdout

def check_source_text(compiler, target, env):
    repo = SOURCE.parents[3]
    readings = (repo / "examples/basic/annotated_readings.blyx").read_bytes()
    # Exercise documentation, nested comments, division and UTF-8 at all three line endings.
    for ending in [b"\n", b"\r\n", b"\r"]:
        src = ending.join(readings.splitlines())
        compile_with(compiler, src, target, env)
        output = run(target, b"", env)
        assert (output.returncode, output.stdout) == (0, "23 °C\n".encode())

    strings = (repo / "tests/direct/string_escapes.blyx").read_bytes()
    compile_with(compiler, strings, target, env)
    scalars = [0, 0x7f, 0x80, 0x7ff, 0x800, 0xd7ff, 0xe000, 0xffff, 0x10000, 0x1f426, 0x10ffff]
    expected = b"/* inside a string */ and // here too\n" + "".join(map(chr, scalars)).encode()
    output = run(target, b"", env)
    assert (output.returncode, output.stdout) == (0, expected + b'\x00\t\n\r\\"')

    for ending in [b"\n", b"\r\n", b"\r"]:
        prefix = b"// module" + ending + 'fn main(){ print!("鳥'.encode()
        for spelling, reason in [
            (br"\q", "unsupported escape"),
            (br"\u1234", "expected '{' after Unicode escape"),
            (br"\u{}", "empty Unicode escape"),
            (br"\u{D800}", "Unicode escape is outside the scalar range"),
            (br"\u{110000}", "Unicode escape is outside the scalar range"),
            (br"\u{41", "expected one to six hex digits and '}' in Unicode escape"),
            (br"\u{1234567}", "expected one to six hex digits and '}' in Unicode escape"),
            (b"\\", "unterminated string escape"),
        ]:
            suffix = b"" if spelling == b"\\" else b'"); }'
            output = run(compiler, prefix + spelling + suffix, env)
            error = f"blyxc: {reason} at source byte {len(prefix)} (line 2, column 21)\n".encode()
            assert (output.returncode, output.stdout, output.stderr) == (1, b"", error), (spelling, output)
        prefix = b"fn main() {}" + ending + b"  "
        output = run(compiler, prefix + b"/* outer /* inner */", env)
        assert output.returncode == 1 and not output.stdout
        assert output.stderr == f"blyxc: unterminated block comment at source byte {len(prefix)} (line 2, column 3)\n".encode()

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("seed", type=Path, help="Stage-zero or self-hosted compiler executable")
    parser.add_argument("--package-dir", type=Path, help="Copy the fixed-point compiler here")
    parser.add_argument("--proof", type=Path, help="Write source, seed and generation SHA-256 digests as JSON")
    parser.add_argument("--require-stage1", action="store_true", help="Require the seed's first build to equal the second generation")
    opts = parser.parse_args()
    seed = opts.seed.resolve()
    env = {**os.environ, "PATH": ""}
    suffix = ".exe" if os.name == "nt" else ""
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        one = root / ("stage1" + suffix)
        two = root / ("stage2" + suffix)
        three = root / ("stage3" + suffix)
        exe = root / ("program" + suffix)
        src = SOURCE.read_bytes()
        first = compile_with(seed, src, one, env)
        second = compile_with(one, src, two, env)
        third = compile_with(two, src, three, env)
        if second != third or (opts.require_stage1 and first != second):
            raise RuntimeError("self-compilation did not reach the required byte-identical generation")
        check_source_text(two, exe, env)
        version = subprocess.run([two, "--version"], capture_output=True, env=env, check=True)
        assert version.stdout.splitlines() == [b"blyxc direct 0.6.0"]
        project = SOURCE.parents[3] / "examples/direct/reading-labels"
        sources = [project / "main.blyx", project / "labels.blyx"]
        project_exe = root / ("project" + suffix)
        def cli(*arguments, data=b""):
            return subprocess.run([two, *arguments], input=data, env=env, capture_output=True, timeout=30)
        for order in [sources, sources[::-1]]:
            checked = cli("check", *order)
            assert (checked.returncode, checked.stdout, checked.stderr) == (0, b"", b"")
            compiled = cli("build", *order, "-o", project_exe)
            assert compiled.returncode == 0, compiled.stderr
            assert run(project_exe, b"", env).stdout == b"Log the reading\nReview the change\n"
            project_exe.unlink()
        assert cli("check", data=b"fn main(){}").returncode == 0
        assert cli("check", sources[0]).returncode == 1
        fixture = root / "bad.blyx"
        fixture.write_bytes(b"// second file\r\n/* open")
        bad = cli("build", sources[0], fixture, "-o", project_exe)
        assert bad.returncode == 1 and not bad.stdout and not project_exe.exists()
        assert b"input 2: unterminated block comment at source byte 16 (line 2, column 1)" in bad.stderr
        fixture.write_bytes(b"fn other(){boot_get(0);}")
        privileged = root / "first.blyx"
        privileged.write_bytes(b"use std::bootstrap; fn main(){}")
        assert b"missing use std::bootstrap" in cli("check", privileged, fixture).stderr
        assert b"duplicate function" in cli("check", sources[0], *sources).stderr
        assert cli("check", *(["a.blyx"] * 129)).returncode == 2
        assert cli("check", root / "missing.blyx").returncode == 1
        for example, expected in [("fibonacci", b"Fibonacci(10):\n55\n"), ("loops", b"Factorial(6):\n720\n10\n")]:
            source = SOURCE.parents[3] / "examples" / "basic" / (example+".blyx")
            target = root / ("space \u03c0 " + example + suffix)
            args = [two, "build", source, "-o", target]
            built = subprocess.run(args, env=env, capture_output=True, timeout=30)
            assert built.returncode == 0, built.stderr
            assert run(target, b"", env).stdout == expected
            before = target.read_bytes()
            assert subprocess.run(args, env=env, capture_output=True).returncode != 0
            assert target.read_bytes() == before, "existing output changed"
        cases = [
            (br'fn same(s:String,t:String)->bool{s==t} fn main(){println!(same("",""));println!(same("a\0b","a\0c"));println!("\u{1f426}"=="' + "🐦".encode() + b'");println!("x"!="xy");}', b"true\nfalse\ntrue\ntrue\n"),
            (b'fn main(){println!("hello, Blyx");}', b"hello, Blyx\n"),
            (b'fn main(){println!(fib(10));} fn fib(n:i64)->i64 {if n<2{return n;} fib(n-1)+fib(n-2)}', b"55\n"),
            (b'fn main(){let mut i=0;while i<4{i+=1;if i==2{continue;} print!(i);}println!();}', b"134\n"),
            (b'fn main(){println!(false && 1/0==1);println!(-17%5);println!(true || 1/0==1);}', b"false\n-2\ntrue\n"),
            (b'fn main(){let n=8;if true{let n=5;println!(n);}println!(n);}', b"5\n8\n"),
            (b'fn main(){println!(-9223372036854775808);}', b"-9223372036854775808\n"),
            (b'fn main(){let x=loop {let unused=3+{break 8;};};println!(x);}', b"8\n"),
        ]
        for code, expected in cases:
            compile_with(two, code, exe, env)
            r = run(exe, b"", env)
            assert (r.returncode, r.stdout) == (0, expected), (code, r)
        fixtures = SOURCE.parents[3] / "tests" / "direct"
        for name, expected in [
            ("scoped-types", b"inner\nouter\nearly\ntail\n5\n"),
            ("function-buckets", b"63\n"),
            ("reduction-temporaries", b"123411\n22\n31\n10\n5\n-1\n0\n3\n18\n19\n67\n39\n3.5\n17\n6\n"),
            ("instruction-widths", b"70\n0\n2147483648\n4294967295\n4294967296\n-9223372036854775808\n"),
        ]:
            compile_with(two, (fixtures / (name + ".blyx")).read_bytes(), exe, env)
            r = run(exe, b"", env)
            assert (r.returncode, r.stdout) == (0, expected), (name, r)
        compile_with(two, b"fn main(){let n=2; println!(dot([n], [n, n]));}", exe, env)
        assert run(exe, b"", env).returncode == 4
        stream = SOURCE.parents[3] / "examples/numerics/stream_score.blyx"
        compile_with(two, stream.read_bytes(), exe, env)
        if sys.platform == "linux":
            import resource

            def limit_address_space():
                limit = 32 * 1024 * 1024
                resource.setrlimit(resource.RLIMIT_AS, (limit, limit))

            r = subprocess.run([exe], capture_output=True, env=env, timeout=30,
                               preexec_fn=limit_address_space)
        else:
            r = run(exe, b"", env)
        assert (r.returncode, r.stdout, r.stderr) == (0, b"55000000\n", b""), r
        for code, diagnostic in [
            (b"fn main(){ {let local=3;} println!(local); }", b"unknown binding"),
            (b"fn main(){ {1}+2 println!(3); }", b"expected semicolon"),
            (b"fn main(){ if true{1}else{2}+3 println!(4); }", b"expected semicolon"),
            (b"fn f(x:str){} fn main(){f(());}", b"type mismatch"),
            (b"fn f()->unit{1} fn main(){}", b"type mismatch"),
            (b"fn main()->str{\"word\"}", b"expected fn main()"),
            (b"fn main(){} fn Aa(){} fn BB(){} fn Aa(){}", b"duplicate function"),
            (b"fn main(){ AaBB(); } fn AaAa(){}", b"unknown function"),
        ]:
            r = run(two, code, env)
            assert r.returncode != 0 and diagnostic in r.stderr and not r.stdout, (code, r)
        compile_with(two,b'fn main(){println!(9223372036854775807+1);}',exe,env)
        assert run(exe,b"",env).returncode == 4
        for code in [b"fn main(){let x=1;x=2;}", b"fn main(){missing();}", b"fn main(){println!(true+1);}", b"fn missing(){}"]:
            r = run(two,code,env)
            assert r.returncode != 0 and not r.stdout and r.stderr, (code,r)
        print(f"PASS: identical stages 2/3 ({len(second)} bytes), execution, overflow and diagnostic checks with empty PATH")
        if opts.proof:
            generations = [seed.read_bytes(), first, second, third]
            record = {
                "source_sha256": hashlib.sha256(src).hexdigest(),
                "empty_path": env["PATH"] == "",
                "generations": [
                    {"stage": n, "bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()}
                    for n, data in enumerate(generations)
                ],
                "stage1_equals_stage2": first == second,
                "stage2_equals_stage3": second == third,
            }
            opts.proof.write_bytes((json.dumps(record, indent=2) + "\n").encode("utf-8"))
        if opts.package_dir:
            opts.package_dir.mkdir(parents=True, exist_ok=True)
            shutil.copy2(two, opts.package_dir / ("blyxc" + suffix))
            print("Compiler SHA-256", hashlib.sha256(second).hexdigest())

if __name__ == "__main__":
    main()
