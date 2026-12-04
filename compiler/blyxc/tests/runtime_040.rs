use std::{fs, process::Command};

const DRIVER: &str = env!("CARGO_BIN_EXE_blyxc");

#[test]
fn deadlines_share_the_clock_epoch_and_saturate_on_all_host_backends() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("clock.blyx");
    fs::write(
        &input,
        r#"use std::rt;
fn main() {
    let start = clock_ns();
    sleep_us(2000);
    println!(deadline_wait(start) < 0);
    let target = clock_ns() + 2000000;
    let slack = deadline_wait(target);
    println!(slack <= 2000000);
    println!(clock_ns() >= target);
    println!(deadline_wait(-9223372036854775807 - 1));
}"#,
    )
    .unwrap();
    let check = |result: std::process::Output| {
        assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
        assert_eq!(
            String::from_utf8(result.stdout).unwrap().replace("\r\n", "\n"),
            "true\ntrue\ntrue\n-9223372036854775808\n"
        );
    };
    check(Command::new(DRIVER).arg("run").arg(&input).output().unwrap());
    let mut backends = vec!["rustc"];
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        backends.push("direct");
    }
    for backend in backends {
        let binary = dir.path().join(format!("clock-{backend}{}", std::env::consts::EXE_SUFFIX));
        let build = Command::new(DRIVER)
            .args(["build", "--backend", backend])
            .arg(&input)
            .arg("-o")
            .arg(&binary)
            .output()
            .unwrap();
        assert!(build.status.success(), "{}", String::from_utf8_lossy(&build.stderr));
        check(Command::new(binary).output().unwrap());
    }
}

#[test]
fn wide_vector_literals_and_large_builtin_calls_do_not_truncate_operand_counts() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("vector.blyx");
    let values = vec!["1"; 65_536].join(",");
    fs::write(&input, format!("fn main() {{ println!(sum([{values}])); }}")).unwrap();
    let result = Command::new(DRIVER).arg("run").arg(&input).output().unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    assert_eq!(String::from_utf8(result.stdout).unwrap().trim(), "65536");
    let args = vec!["0"; 256].join(",");
    fs::write(&input, format!("use std::rt; fn main() {{ clock_ns({args}); }}")).unwrap();
    let result = Command::new(DRIVER).arg("run").arg(input).output().unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("clock_ns takes 0 arguments"));
}
