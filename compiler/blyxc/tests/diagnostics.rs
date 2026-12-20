use std::{fs, path::Path, process::Command};

fn cli(dir: &Path, args: &[&str], status: i32) -> (String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_blyx"))
        .args(args)
        .current_dir(dir)
        .env("NO_COLOR", "1")
        .output()
        .unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap().replace("\r\n", "\n");
    let stderr = String::from_utf8(out.stderr).unwrap().replace("\r\n", "\n");
    assert_eq!(out.status.code(), Some(status), "{args:?}: {stdout}\n{stderr}");
    (stdout, stderr)
}

#[test]
fn multiline_lexical_ranges_and_imports_use_real_source_columns() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let dep = root.join("dep.blyx");
    fs::write(&dep, "fn okay() {}\r\n\t/*🐦\r\n\tabc\r\n\tend").unwrap();
    fs::write(root.join("main.blyx"), "use dep; fn main() {}").unwrap();
    for (args, status) in [
        (&["check", "dep.blyx"][..], 1),
        (&["run", "main.blyx"][..], 1),
        (&["build", "main.blyx", "--backend", "rustc"][..], 1),
    ] {
        let (_, err) = cli(root, args, status);
        assert!(err.contains("error[E0002]"), "{err}");
        assert!(err.contains("dep.blyx:2:2..4:5"), "{err}");
        assert!(err.contains("2 |     /*🐦\n  |     ^^^^"), "{err}");
        assert!(err.contains("4 |     end\n  | ^^^^^^^"), "{err}");
        assert!(!err.contains('\r') && !err.contains('\x1b'));
    }
    fs::write(&dep, "/*\nfirst\nsecond\nhidden-middle\nfourth\nfifth\nend\n").unwrap();
    let (_, err) = cli(root, &["check", "dep.blyx"], 1);
    assert!(err.contains("1:1..8:1") && err.contains("7 | end"), "{err}");
    assert!(err.contains("| …") && !err.contains("hidden-middle") && !err.contains("8 |"));
    fs::write(&dep, "fn okay() {\n").unwrap();
    let (_, err) = cli(root, &["check", "dep.blyx"], 1);
    assert!(err.contains("dep.blyx:2:1\n2 | \n  | ^"), "{err}");
    fs::write(&dep, "/* valid\n  comment */\nfn okay() {}").unwrap();
    assert!(cli(root, &["check", "dep.blyx"], 0).1.is_empty());
}

#[test]
fn suggestions_respect_scope_ambiguity_and_lazy_execution() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let main = root.join("main.blyx");
    for (body, suggestion) in [
        ("let samples = 2; println!(sampels);", "samples"),
        ("let mut samples = 2; sampels += 1;", "samples"),
        ("let mut samples = 2; sampels = 1;", "samples"),
        ("let samples = 0; { let samples = 1; println!(sampels); }", "samples"),
        ("cosine_similarty([1.0], [1.0]);", "cosine_similarity"),
        ("println(2);", "println!"),
        ("calculte();", "calculate"),
    ] {
        fs::write(&main, format!("fn calculate() {{}}\nfn main() {{ {body} }}")).unwrap();
        let (_, err) = cli(root, &["run", "main.blyx"], 4);
        assert!(
            err.contains("[E0101]") && err.contains(&format!("did you mean `{suggestion}`?")),
            "{err}"
        );
        assert!(err.contains("main.blyx:2:"), "{err}");
    }
    for body in [
        "let light = 0; let right = 1; println!(eight);",
        "{ let samples = 1; } println!(sampels);",
        "println!(sampels); let samples = 1;",
        "let samples = 1; println!(worldwide);",
    ] {
        fs::write(&main, format!("fn main() {{ {body} }}")).unwrap();
        let (_, err) = cli(root, &["run", "main.blyx"], 4);
        assert!(err.contains("[E0101]") && !err.contains("did you mean"), "{err}");
    }
    fs::write(
        root.join("dep.blyx"),
        "fn secret_fn() {} pub fn calculate() { let samples = 1; println!(sampels); }",
    )
    .unwrap();
    fs::write(&main, "use dep; fn main(){ calculte(); }").unwrap();
    assert!(cli(root, &["run", "main.blyx"], 4).1.contains("did you mean `calculate`?"));
    fs::write(&main, "use dep; fn main(){ secrt_fn(); }").unwrap();
    assert!(!cli(root, &["run", "main.blyx"], 4).1.contains("did you mean"));
    fs::write(&main, "use dep; fn main(){ calculate(); }").unwrap();
    assert!(cli(root, &["run", "main.blyx"], 4).1.contains("dep.blyx:1:"));
    fs::write(&main, "fn main() { println!(true || missing()); }").unwrap();
    assert_eq!(cli(root, &["run", "main.blyx"], 0), ("true\n".into(), "".into()));
    fs::write(&main, "strcut Point { x: i64 }").unwrap();
    assert!(cli(root, &["check", "main.blyx"], 1).1.contains("did you mean `struct`?"));
    for (import, suggests) in [("use std::json;", true), ("", false)] {
        fs::write(&main, format!("{import} fn main() {{ json_pionter(\"{{}}\", \"\"); }}"))
            .unwrap();
        assert_eq!(
            cli(root, &["run", "main.blyx"], 4).1.contains("did you mean `json_pointer`?"),
            suggests
        );
    }
}

#[test]
fn type_hints_describe_the_actual_operand_and_suggest_executable_code() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let main = root.join("main.blyx");
    for (body, expected) in [
        ("let count=10; if count { println!(1); }", "count != 0"),
        ("if \"true\" { println!(1); }", "without quotes"),
        ("println!(at([1.0], 0.5));", "integer literal"),
        ("println!(1 + \"sensitive input\");", "expected a number, got str"),
        ("println!(\"sensitive input\" + 2.0);", "expected a number, got str"),
        ("let a=1; let b=\"sensitive input\"; if a < b {}", "expected a number, got str"),
    ] {
        fs::write(&main, format!("fn main() {{ {body} }}")).unwrap();
        let (_, err) = cli(root, &["run", "main.blyx"], 4);
        assert!(err.contains("[E0102]") && err.contains(expected), "{err}");
        assert!(!err.contains("sensitive input"), "{err}");
    }
    fs::write(&main, "fn main() { let count = 10; if count != 0 { println!(42); } }").unwrap();
    assert_eq!(cli(root, &["run", "main.blyx"], 0).0, "42\n");
    assert!(cli(root, &["explain", "E0101"], 0).0.contains("scope"));
    assert!(cli(root, &["explain", "E0102"], 0).0.contains("count != 0"));
    assert!(!cli(root, &["explain", "E9999"], 1).1.is_empty());
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn direct_codegen_reports_real_annotation_mismatches_and_visible_names() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for (body, code, help) in [
        ("let flag: bool = 3; println!(flag);", "E0102", "count != 0"),
        ("let samples = 3; println!(sampels);", "E0101", "did you mean `samples`?"),
    ] {
        fs::write(root.join("main.blyx"), format!("fn main() {{ {body} }}")).unwrap();
        let (_, err) = cli(root, &["build", "main.blyx", "--backend", "direct", "-o", "out"], 1);
        assert!(err.contains(code) && err.contains(help), "{err}");
        assert!(!root.join("out").exists());
    }
}

#[test]
fn malformed_snippets_emit_structured_diagnostics_with_locations() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let main = root.join("bad.blyx");
    for (snippet, expected_fragment) in [
        ("fn main() { let s = \"unterminated; }", "bad.blyx:1:"),
        ("fn main( { }", "bad.blyx:1:"),
        ("fn main() {\n    let x = ;\n}", "bad.blyx:2:"),
    ] {
        fs::write(&main, snippet).unwrap();
        let (_, err) = cli(root, &["check", "bad.blyx"], 1);
        assert!(err.contains("error["), "missing error code for `{snippet}`: {err}");
        assert!(err.contains(expected_fragment), "missing location `{expected_fragment}`: {err}");
    }
}
