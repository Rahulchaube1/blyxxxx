use std::{fs, process::Command};

const DRIVER: &str = env!("CARGO_BIN_EXE_blyxc");

#[test]
fn simd_vector_math_matches_between_vm_and_native() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("simd_vec.blyx");
    fs::write(
        &path,
        r#"
fn main() {
    let a = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0, 17.0, 18.0];
    let b = [18.0, 17.0, 16.0, 15.0, 14.0, 13.0, 12.0, 11.0, 10.0, 9.0, 8.0, 7.0, 6.0, 5.0, 4.0, 3.0, 2.0, 1.0];
    println!(sum(a));
    println!(dot(a, b));
    println!(squared_distance(a, b));
    println!(vec_norm([3.0, 4.0]));
    println!(cosine_similarity([1.0, 0.0], [1.0, 0.0]));
    println!(sum(vec_add([1.0, 2.0], [3.0, 4.0])));
    println!(sum(vec_sub([10.0, 8.0], [3.0, 2.0])));
    println!(sum(vec_scale([2.0, 3.0], 4.0)));
}
"#,
    )
    .unwrap();
    let bin = dir.path().join(format!("simd_vec{}", std::env::consts::EXE_SUFFIX));
    let built = Command::new(DRIVER).arg("build").arg(&path).arg("-o").arg(&bin).output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));

    let vm_out = Command::new(DRIVER).arg("run").arg(&path).output().unwrap();
    let nat_out = Command::new(&bin).output().unwrap();
    assert!(vm_out.status.success(), "{}", String::from_utf8_lossy(&vm_out.stderr));
    assert!(nat_out.status.success(), "{}", String::from_utf8_lossy(&nat_out.stderr));

    let expected = "171\n1140\n1938\n5\n1\n10\n13\n20\n";
    assert_eq!(String::from_utf8(vm_out.stdout).unwrap().replace("\r\n", "\n"), expected);
    assert_eq!(String::from_utf8(nat_out.stdout).unwrap().replace("\r\n", "\n"), expected);
}

#[test]
fn for_match_bitwise_and_rt_clock_agree_across_backends() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("features.blyx");
    fs::write(
        &path,
        r#"
use std::rt;

fn classify(x: i64) -> String {
    match x {
        -1 => "neg",
        0 => "zero",
        1 => "one",
        _ => "many",
    }
}

fn nested_ret(x: i64) -> i64 {
    1 + { if x > 0 { return 40 + x; } 0 }
}

fn main() {
    let t0 = clock_ns();
    let mut acc = 0;
    for i in 0..10 {
        if i == 5 { continue; }
        acc += i & 7;
    }
    for m in 9223372036854775806..=9223372036854775807 {
        if m == 9223372036854775807 { acc += 1; }
    }
    let bits = ((0xF0 & 0x3C) | 0x03) ^ (1 << 4);
    let t1 = clock_ns();
    println!(acc);
    println!(bits);
    println!(classify(-1));
    println!(classify(1));
    println!(nested_ret(2));
    println!(t1 >= t0);
}
"#,
    )
    .unwrap();
    let expected = "25\n35\nneg\none\n42\ntrue\n";

    // Bytecode VM
    let vm_out = Command::new(DRIVER).arg("run").arg(&path).output().unwrap();
    assert!(vm_out.status.success(), "{}", String::from_utf8_lossy(&vm_out.stderr));
    assert_eq!(String::from_utf8(vm_out.stdout).unwrap().replace("\r\n", "\n"), expected);

    // Default native build (uses direct x86-64 ELF on Linux x86-64!)
    let bin = dir.path().join(format!("features{}", std::env::consts::EXE_SUFFIX));
    let built = Command::new(DRIVER).arg("build").arg(&path).arg("-o").arg(&bin).output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    let nat_out = Command::new(&bin).output().unwrap();
    assert!(nat_out.status.success(), "{}", String::from_utf8_lossy(&nat_out.stderr));
    assert_eq!(String::from_utf8(nat_out.stdout).unwrap().replace("\r\n", "\n"), expected);

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        // Direct ELF binary should be ultra-lightweight (< 12 KiB!)
        let size = fs::metadata(&bin).unwrap().len();
        assert!(size < 12_288, "expected compact direct ELF binary, got {size} bytes");

        // Overflow trap must exit with status 4
        let trap_src = dir.path().join("trap.blyx");
        fs::write(&trap_src, "fn main() { println!(9223372036854775807 + 1); }").unwrap();
        let trap_bin = dir.path().join("trap");
        let tb = Command::new(DRIVER)
            .args(["build", "--backend", "direct"])
            .arg(&trap_src)
            .arg("-o")
            .arg(&trap_bin)
            .output()
            .unwrap();
        assert!(tb.status.success(), "{}", String::from_utf8_lossy(&tb.stderr));
        let tr = Command::new(&trap_bin).output().unwrap();
        assert_eq!(tr.status.code(), Some(4));
    }
}

#[test]
fn direct_optimizer_trl_tco_shrinkwrap_and_div_edge_cases() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("opt_edge.blyx");
    fs::write(
        &src,
        r#"
fn fib(n: i64) -> i64 { if n <= 1 { n } else { fib(n - 1) + fib(n - 2) } }
fn fact(n: i64) -> i64 { if n <= 1 { 1 } else { n * fact(n - 1) } }
fn gcd(a: i64, b: i64) -> i64 { if b == 0 { a } else { gcd(b, a % b) } }
fn sum_tail(n: i64, acc: i64) -> i64 { if n <= 0 { acc } else { sum_tail(n - 1, acc + n) } }
fn add_one(x: i64) -> i64 { x + 1 }

fn main() {
    println!(fib(-5));
    println!(fib(0));
    println!(fib(1));
    println!(fib(2));
    println!(fib(10));
    println!(fact(0));
    println!(fact(20));
    println!(gcd(1071, 462));
    println!(gcd(0, 7));
    println!(gcd(7, 0));
    println!(sum_tail(100000, 0));
    println!(add_one(41));
    let mut neg = -7;
    println!(neg / 2);
    println!(neg % 2);
    let mut neg8 = -8;
    println!(neg8 / 4);
    println!(neg8 % 4);
    let big = 10000000000;
    let d3 = 3;
    println!(big / d3);
    println!((-big) / d3);
    println!((-big) % d3);
}
"#,
    )
    .unwrap();

    let expected = "-5\n0\n1\n1\n55\n1\n2432902008176640000\n21\n7\n7\n5000050000\n42\n-3\n-1\n-2\n0\n3333333333\n-3333333333\n-1\n";
    let bin = dir.path().join(format!("opt_edge{}", std::env::consts::EXE_SUFFIX));
    let built = Command::new(DRIVER).arg("build").arg(&src).arg("-o").arg(&bin).output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    let out = Command::new(&bin).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(String::from_utf8(out.stdout).unwrap().replace("\r\n", "\n"), expected);

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        // Deep 1,000,000-iteration tail recursion must run in O(1) stack space without overflowing
        let deep = dir.path().join("deep_tco.blyx");
        fs::write(
            &deep,
            "fn sum_tail(n: i64, acc: i64) -> i64 { if n <= 0 { acc } else { sum_tail(n - 1, acc + n) } }\nfn main() { println!(sum_tail(1000000, 0)); }\n",
        )
        .unwrap();
        let deep_bin = dir.path().join("deep_tco");
        let b = Command::new(DRIVER)
            .args(["build", "--backend", "direct"])
            .arg(&deep)
            .arg("-o")
            .arg(&deep_bin)
            .output()
            .unwrap();
        assert!(b.status.success(), "{}", String::from_utf8_lossy(&b.stderr));
        let r = Command::new(&deep_bin).output().unwrap();
        assert!(r.status.success());
        assert_eq!(String::from_utf8(r.stdout).unwrap(), "500000500000\n");

        // Overflow & division traps must all exit with status 4
        for (name, code) in [
            (
                "fact21",
                "fn fact(n: i64) -> i64 { if n <= 1 { 1 } else { n * fact(n - 1) } }\nfn main() { println!(fact(21)); }",
            ),
            (
                "add_trl_ovf",
                "fn sum_big(n: i64) -> i64 { if n <= 0 { 0 } else { 9000000000000000000 + sum_big(n - 1) } }\nfn main() { println!(sum_big(2)); }",
            ),
            ("min_div", "fn main() { let a = -9223372036854775808; let b = -1; println!(a / b); }"),
        ] {
            let p = dir.path().join(format!("{name}.blyx"));
            let ob = dir.path().join(name);
            fs::write(&p, code).unwrap();
            let b = Command::new(DRIVER)
                .args(["build", "--backend", "direct"])
                .arg(&p)
                .arg("-o")
                .arg(&ob)
                .output()
                .unwrap();
            assert!(b.status.success(), "{name}: {}", String::from_utf8_lossy(&b.stderr));
            let r = Command::new(&ob).output().unwrap();
            assert_eq!(r.status.code(), Some(4), "expected trap exit 4 for {name}");
        }
    }
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn direct_bare_metal_f64_avx2_simd_and_rt() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("simd_direct.blyx");
    fs::write(
        &src,
        r#"
use std::rt;

fn scale_sum(v: vector, s: f64) -> f64 {
    sum(vec_scale(v, s))
}

fn main() {
    let x = 0.05;
    let y = -0.25;
    println!(x);
    println!(y);
    let mut acc = 1.5;
    acc += 2.25;
    acc -= 0.75;
    acc *= 2.0;
    acc /= 3.0;
    println!(acc);

    let zero = 0.0;
    let nan = zero / zero;
    println!(nan == nan);
    println!(nan != nan);
    println!(nan < 0.0);
    println!(nan > 0.0);
    println!(1.0 / zero);
    println!((-1.0) / zero);

    let dyn_v = [x * 20.0, 2.0, 3.0, 4.0, 5.0];
    println!(vec_len(dyn_v));
    println!(at(dyn_v, 0));
    println!(at(dyn_v, 4));
    println!(scale_sum(dyn_v, 2.0));

    let t0 = clock_ns();
    sleep_us(100);
    let target = clock_ns() + 250000;
    let slack = deadline_wait(target);
    println!(clock_ns() >= target && slack <= 250000 && t0 >= 0);
}
"#,
    )
    .unwrap();

    let bin = dir.path().join("simd_direct");
    let b = Command::new(DRIVER)
        .args(["build", "--backend", "direct"])
        .arg(&src)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(b.status.success(), "{}", String::from_utf8_lossy(&b.stderr));

    // Bare-metal AVX2+FMA binary with full float/vector runtime must be < 16 KiB!
    let size = fs::metadata(&bin).unwrap().len();
    assert!(size < 16_384, "expected compact bare-metal AVX2 ELF, got {size} bytes");

    let r = Command::new(&bin).output().unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    let expected = "0.05\n-0.25\n2\nfalse\ntrue\nfalse\nfalse\ninf\n-inf\n5\n1\n5\n30\ntrue\n";
    assert_eq!(String::from_utf8(r.stdout).unwrap(), expected);

    // Vector bounds & length mismatch traps must exit with status 4
    for (name, code) in [
        ("oob_neg", "fn main() { println!(at([1.0, 2.0], -1)); }"),
        ("oob_hi", "fn main() { println!(at([1.0, 2.0], 2)); }"),
        ("dot_mismatch", "fn main() { println!(dot([1.0], [1.0, 2.0])); }"),
    ] {
        let p = dir.path().join(format!("{name}.blyx"));
        let ob = dir.path().join(name);
        fs::write(&p, code).unwrap();
        let built = Command::new(DRIVER)
            .args(["build", "--backend", "direct"])
            .arg(&p)
            .arg("-o")
            .arg(&ob)
            .output()
            .unwrap();
        assert!(built.status.success(), "{name}: {}", String::from_utf8_lossy(&built.stderr));
        let run = Command::new(&ob).output().unwrap();
        assert_eq!(run.status.code(), Some(4), "expected trap exit 4 for {name}");
    }
}
