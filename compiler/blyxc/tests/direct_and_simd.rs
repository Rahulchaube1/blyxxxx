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
