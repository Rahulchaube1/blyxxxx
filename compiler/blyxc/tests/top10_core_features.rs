use std::fs;
use std::process::Command;

const BLYXC: &str = env!("CARGO_BIN_EXE_blyxc");

fn run_vm(source: &str) -> std::process::Output {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("prog.blyx");
    fs::write(&file, source).unwrap();
    Command::new(BLYXC).args(["run"]).arg(&file).output().unwrap()
}

fn build_and_run(source: &str, backend: &str) -> std::process::Output {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("prog.blyx");
    let exe = dir.path().join(if cfg!(windows) { "prog.exe" } else { "prog" });
    fs::write(&file, source).unwrap();
    let build = Command::new(BLYXC)
        .args(["build"])
        .arg(&file)
        .args(["--backend", backend, "-o"])
        .arg(&exe)
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "build ({backend}) failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&build.stdout),
        String::from_utf8_lossy(&build.stderr)
    );
    Command::new(&exe).output().unwrap()
}

#[test]
fn shebang_consts_and_assertions_match_across_backends() {
    let source = r#"#!/usr/bin/env blyx
const BASE: i64 = 10;
const LIMIT: i64 = BASE * 4 + 2;
const SCALE: f64 = 1.5;
const ENABLED: bool = true;
const LABEL: str = "blyx-top10";

fn check_shadow(LIMIT: i64) -> i64 {
    LIMIT + 1
}

fn main() {
    assert!(ENABLED);
    assert!(LIMIT == 42, "expected 42");
    assert_eq!(LIMIT, 42);
    assert_eq!(SCALE + 0.5, 2.0);
    assert_eq!(LABEL, "blyx-top10");
    assert_eq!(check_shadow(99), 100);
    let BASE = 7;
    assert_eq!(BASE, 7);
    println!(LIMIT);
}
"#;

    let vm = run_vm(source);
    assert!(vm.status.success(), "vm stderr: {}", String::from_utf8_lossy(&vm.stderr));
    assert_eq!(String::from_utf8_lossy(&vm.stdout).replace("\r\n", "\n"), "42\n");

    let native = build_and_run(source, "rustc");
    assert!(native.status.success(), "rustc stderr: {}", String::from_utf8_lossy(&native.stderr));
    assert_eq!(String::from_utf8_lossy(&native.stdout).replace("\r\n", "\n"), "42\n");

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        let direct = build_and_run(source, "direct");
        assert!(
            direct.status.success(),
            "direct stderr: {}",
            String::from_utf8_lossy(&direct.stderr)
        );
        assert_eq!(String::from_utf8_lossy(&direct.stdout).replace("\r\n", "\n"), "42\n");
    }
}

#[test]
fn failed_assertions_exit_with_status_4_across_backends() {
    let cases = [
        ("assert_false", "fn main() { assert!(1 == 2); }"),
        ("assert_msg", "fn main() { assert!(false, \"boom\"); }"),
        ("assert_eq_fail", "fn main() { assert_eq!(2 + 2, 5); }"),
    ];
    for (name, src) in cases {
        let vm = run_vm(src);
        assert_eq!(vm.status.code(), Some(4), "vm {name} expected status 4");
        if name == "assert_msg" {
            assert!(
                String::from_utf8_lossy(&vm.stderr).contains("boom"),
                "vm stderr missing message: {}",
                String::from_utf8_lossy(&vm.stderr)
            );
        }

        let native = build_and_run(src, "rustc");
        assert_eq!(native.status.code(), Some(4), "rustc {name} expected status 4");
        if name == "assert_msg" {
            assert!(
                String::from_utf8_lossy(&native.stderr).contains("boom"),
                "rustc stderr missing message: {}",
                String::from_utf8_lossy(&native.stderr)
            );
        }

        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        {
            let direct = build_and_run(src, "direct");
            assert_eq!(direct.status.code(), Some(4), "direct {name} expected status 4");
        }
    }
}

#[test]
fn const_assignment_and_type_mismatch_fail_cleanly() {
    let assign_const = r#"
const X: i64 = 10;
fn main() {
    X = 20;
}
"#;
    let vm = run_vm(assign_const);
    assert_eq!(vm.status.code(), Some(4));
    assert!(String::from_utf8_lossy(&vm.stderr).contains("cannot assign to constant"));

    let bad_const = r#"
const BAD: i64 = "not-an-int";
fn main() {
    println!(BAD);
}
"#;
    let vm_bad = run_vm(bad_const);
    assert_eq!(vm_bad.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&vm_bad.stderr).contains("does not match declared type"));
}

#[test]
fn std_fs_disk_output_roundtrip_and_errors() {
    let dir = tempfile::tempdir().unwrap();
    let program = dir.path().join("fs_io.blyx");
    let exe = dir.path().join(if cfg!(windows) { "fs_io.exe" } else { "fs_io" });
    let work = dir.path().join("workspace");

    let source = r#"
use std::cli;
use std::fs;

fn main() {
    let args = cli_args();
    let root = args_at(args, 0);
    let nested = path_join(root, "reports/2026");
    create_dir(nested);
    assert!(is_dir(nested), "nested directory should exist");

    let out = path_join(nested, "summary.txt");
    write_text(out, "alpha\n");
    assert!(is_file(out), "written file should exist");
    append_text(out, "beta\n");

    let body = read_text(out);
    assert_eq!(body, "alpha\nbeta\n");
    print!(body);

    remove_file(out);
    assert!(!is_file(out), "removed file should not exist");
}
"#;
    fs::write(&program, source).unwrap();

    let build = Command::new(BLYXC)
        .args(["build"])
        .arg(&program)
        .args(["--backend", "rustc", "-o"])
        .arg(&exe)
        .output()
        .unwrap();
    assert!(build.status.success(), "{}", String::from_utf8_lossy(&build.stderr));

    let run = Command::new(&exe).arg(&work).output().unwrap();
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(String::from_utf8_lossy(&run.stdout).replace("\r\n", "\n"), "alpha\nbeta\n");

    // Writing to a nonexistent parent directory must fail with exit status 4.
    let bad_src = r#"
use std::cli;
use std::fs;
fn main() {
    let p = args_at(cli_args(), 0);
    write_text(p, "fail");
}
"#;
    let bad_prog = dir.path().join("fs_err.blyx");
    let bad_exe = dir.path().join(if cfg!(windows) { "fs_err.exe" } else { "fs_err" });
    fs::write(&bad_prog, bad_src).unwrap();
    let bad_build = Command::new(BLYXC)
        .args(["build"])
        .arg(&bad_prog)
        .args(["--backend", "rustc", "-o"])
        .arg(&bad_exe)
        .output()
        .unwrap();
    assert!(bad_build.status.success(), "{}", String::from_utf8_lossy(&bad_build.stderr));
    let missing = dir.path().join("does-not-exist").join("out.txt");
    let bad_run = Command::new(&bad_exe).arg(&missing).output().unwrap();
    assert_eq!(bad_run.status.code(), Some(4));
}
