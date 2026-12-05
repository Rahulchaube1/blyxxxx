use std::{
    fs,
    process::{Command, Output},
};

const DRIVER: &str = env!("CARGO_BIN_EXE_blyxc");

fn stdout(output: Output) -> String {
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).unwrap().replace("\r\n", "\n")
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn direct_float_output_and_cosine_match_the_reference() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("floats.blyx");
    let binary = dir.path().join("floats");
    let mut source = String::from("fn show(x: f64) { println!(x); } fn main() {\n");
    let mut samples = vec![
        0.0,
        -0.0,
        f64::from_bits(1),
        f64::MIN_POSITIVE,
        f64::from_bits(0x000f_ffff_ffff_ffff),
        f64::MAX,
        1e-20,
        -1e100,
        0.84551240822557006,
        9.999999999999998,
        f64::from_bits(1.0_f64.to_bits() - 1),
        f64::from_bits(1.0_f64.to_bits() + 1),
    ];
    // Exercise a reproducible spread of mantissas and exponents as source,
    // through the lexer, VM, optimiser, formatter and generated executable.
    let mut bits = 0x997e_c6d2_1f2a_3c45_u64;
    for _ in 0..192 {
        bits ^= bits << 13;
        bits ^= bits >> 7;
        bits ^= bits << 17;
        let n = f64::from_bits(bits);
        if n.is_finite() {
            samples.push(n);
        }
    }
    let mut expected = String::new();
    for n in samples {
        source.push_str(&format!("show({n:e});\n"));
        expected.push_str(&format!("{n}\n"));
    }
    source.push_str("println!(cosine_similarity([5e-324], [-1.7976931348623157e308]));\n");
    source.push_str("println!(cosine_similarity([1.7976931348623157e308, 0.0], [0.0, 5e-324]));\n");
    source.push_str("let s = cosine_similarity([1.0, 1e-16, 1.0], [1.0, 1.0, -1.0]); println!(s > 4e-17 && s < 4.1e-17);\n");
    source.push_str("let c = cosine_similarity([1.0,0.0,0.0,0.0,1e-16,0.0,0.0,0.0,1.0], [1.0,0.0,0.0,0.0,1.0,0.0,0.0,0.0,-1.0]); println!(c > 4e-17 && c < 4.1e-17); }");
    expected.push_str("-1\n0\ntrue\ntrue\n");
    fs::write(&path, source).unwrap();
    stdout(
        Command::new(DRIVER)
            .args(["build", "--backend", "direct"])
            .arg(&path)
            .arg("-o")
            .arg(&binary)
            .output()
            .unwrap(),
    );
    assert_eq!(stdout(Command::new(&binary).output().unwrap()), expected);
    assert_eq!(stdout(Command::new(DRIVER).arg("run").arg(&path).output().unwrap()), expected);
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn direct_optimization_preserves_names_types_and_extreme_guards() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("locals.blyx");
    let binary = dir.path().join("out");
    fs::write(
        &path,
        r#"
        fn add(a:i64,b:i64)->i64 { a+b }
        fn guard(n:i64)->i64 { if n <= 9223372036854775807 { 2 } else { n + guard(n-1) } }
        fn main() { let __inl_0_a=42; println!(add(1,__inl_0_a)); println!(guard(1)); }
    "#,
    )
    .unwrap();
    stdout(
        Command::new(DRIVER)
            .args(["build", "--backend", "direct"])
            .arg(&path)
            .arg("-o")
            .arg(&binary)
            .output()
            .unwrap(),
    );
    assert_eq!(stdout(Command::new(&binary).output().unwrap()), "43\n2\n");
    fs::write(&path, r#"fn bad(x:String)->String { x + 0 } fn main() { println!(bad("value")); }"#)
        .unwrap();
    assert!(
        !Command::new(DRIVER)
            .args(["build", "--backend", "direct"])
            .arg(&path)
            .arg("-o")
            .arg(&binary)
            .output()
            .unwrap()
            .status
            .success()
    );
}

#[test]
fn installed_driver_builds_with_the_bundled_selfhost_or_explains_platform_support() {
    let dir = tempfile::tempdir().unwrap();
    let one = dir.path().join("main source.blyx");
    let two = dir.path().join("helper.blyx");
    let binary = dir.path().join(format!("result{}", std::env::consts::EXE_SUFFIX));
    fs::write(&one, "fn main() { println!(twice(21)); }").unwrap();
    fs::write(&two, "fn twice(n: i64) -> i64 { return n*2; }").unwrap();
    // Exercise a real installation with a stale helper from a previous version.
    let installed = dir.path().join(format!("blyxc{}", std::env::consts::EXE_SUFFIX));
    fs::copy(DRIVER, &installed).unwrap();
    fs::write(
        dir.path().join(format!("blyxc-selfhost{}", std::env::consts::EXE_SUFFIX)),
        b"obsolete bundle component",
    )
    .unwrap();
    let output = Command::new(&installed)
        .env("PATH", "")
        .args(["build", "--backend", "selfhost"])
        .arg(&one)
        .arg(&two)
        .arg("-o")
        .arg(&binary)
        .output()
        .unwrap();
    if cfg!(all(target_arch = "x86_64", any(target_os = "windows", target_os = "linux"))) {
        stdout(output);
        assert_eq!(stdout(Command::new(&binary).output().unwrap()), "42\n");
        let before = fs::read(&two).unwrap();
        let blocked = Command::new(DRIVER)
            .args(["build", "--backend", "selfhost"])
            .arg(&one)
            .arg(&two)
            .arg("-o")
            .arg(&two)
            .output()
            .unwrap();
        assert!(!blocked.status.success());
        assert_eq!(fs::read(&two).unwrap(), before);
        fs::write(&one, "fn main() { return @; }").unwrap();
        let failed = Command::new(DRIVER)
            .args(["build", "--backend", "selfhost"])
            .arg(&one)
            .arg("-o")
            .arg(&binary)
            .output()
            .unwrap();
        assert!(!failed.status.success());
        assert_eq!(stdout(Command::new(&binary).output().unwrap()), "42\n");
    } else {
        assert!(!output.status.success());
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("Windows x86-64 and Linux x86-64")
        );
    }
}
