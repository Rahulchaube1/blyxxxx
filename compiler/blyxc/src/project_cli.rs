use blyx_ast::Item;
use blyx_lexer::{BlyxLexer, TokenKind};
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

pub fn usage() {
    println!("Blyx {}\nUsage: blyx <command> [options]", env!("CARGO_PKG_VERSION"));
    println!("  new <directory>           Create a project, an example and an executable test");
    println!("  check [file]              Check Blyx syntax");
    println!(
        "  run [file] [-- args...]   Run a program (native for host I/O or program arguments)"
    );
    println!(
        "  build [file] [options]    Build an executable; accepts --backend, --target, --linker, --incremental, --debuginfo and -o"
    );
    println!(
        "  test [file]               Run tests/*.blyx and compare available .expected.txt files"
    );
    println!("  fmt [--check] [file]      Format source files or check their layout");
    println!("  doc [file]                Generate target/doc/index.md from source declarations");
    println!("  add <package[@version]>   Install a Blyx Nest dependency");
    println!(
        "  install | publish [args]  Restore locked dependencies or submit a package via Nest"
    );
    println!("  lsp | dap                 Start the language server or source debugger on stdio");
    println!("  explain <code>            Look up a compiler diagnostic");
}

fn project_root() -> Result<PathBuf, String> {
    let cwd = env::current_dir().map_err(|e| e.to_string())?;
    let root = cwd.ancestors().find(|p| p.join("Blyx.toml").is_file());
    root.map(Path::to_owned).ok_or("no Blyx.toml found; pass a .blyx file or use blyx new".into())
}

fn entry() -> Result<PathBuf, String> {
    let root = project_root()?;
    ["main.blyx", "src/main.blyx"]
        .iter()
        .map(|p| root.join(p))
        .find(|p| p.is_file())
        .ok_or("no main.blyx or src/main.blyx in this project".into())
}

fn source_files(dir: &Path, paths: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        if kind.is_file() && path.extension().is_some_and(|e| e == "blyx") {
            paths.push(path);
        } else if kind.is_dir() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if !name.starts_with('.') && !matches!(&*name, "vendor" | "target" | "node_modules") {
                source_files(&path, paths)?;
            }
        }
    }
    Ok(())
}

fn sources(explicit: Option<&String>, tests: bool) -> Result<Vec<PathBuf>, String> {
    if let Some(file) = explicit {
        let path = PathBuf::from(file);
        if !path.is_file() || path.extension().is_none_or(|e| e != "blyx") {
            return Err(format!("expected an existing .blyx file: {file}"));
        }
        return Ok(vec![path]);
    }
    let root = project_root()?;
    let dir = if tests { root.join("tests") } else { root };
    let mut files = Vec::new();
    source_files(&dir, &mut files).map_err(|e| format!("{}: {e}", dir.display()))?;
    files.sort();
    if files.is_empty() {
        return Err(format!("no .blyx files in {}", dir.display()));
    }
    Ok(files)
}

fn new_project(name: &str) -> Result<(), String> {
    let dir = Path::new(name);
    let stem = dir.file_name().and_then(|s| s.to_str()).ok_or("expected a project directory")?;
    if stem.chars().any(|c| c.is_control()) {
        return Err("invalid project directory name".into());
    }
    let slug: String = stem
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '-' })
        .collect();
    // create_dir fails if another process or a user already owns this directory.
    fs::create_dir(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    let init = || -> io::Result<()> {
        fs::write(
            dir.join("Blyx.toml"),
            format!("[package]\nname = \"{slug}\"\nversion = \"0.1.0\"\n\n[dependencies]\n"),
        )?;
        fs::write(dir.join("main.blyx"), "fn main() {\n    println!(\"Hello, Blyx!\");\n}\n")?;
        fs::create_dir(dir.join("tests"))?;
        fs::write(dir.join("tests/smoke.blyx"), "fn main() {\n    println!(6 * 7);\n}\n")?;
        fs::write(dir.join("tests/smoke.expected.txt"), "42\n")
    };
    init().map_err(|e| format!("could not finish {}: {e}", dir.display()))?;
    println!("Created {}", dir.display());
    Ok(())
}

pub(super) fn run(args: &[String]) -> Result<(), String> {
    let separator = args.iter().position(|s| s == "--").unwrap_or(args.len());
    let (options, rest) = args.split_at(separator);
    let (file, options) = if options.first().is_some_and(|s| !s.starts_with('-')) {
        (PathBuf::from(&options[0]), &options[1..])
    } else {
        (entry()?, options)
    };
    let source = file.to_str().ok_or("source path is not UTF-8")?.to_owned();
    let graph = blyxc::modules::ModuleGraph::load(&file, super::parse_source(&source))?;
    if rest.is_empty() && !graph.requires_native() {
        super::run_graph(&graph, options);
    } else {
        if !options.is_empty() {
            return Err("native program arguments must follow --".into());
        }
        super::cmd_native_run(std::iter::once(source.into()).chain(rest.iter().map(Into::into)));
    }
    Ok(())
}

fn tests(files: Vec<PathBuf>) -> Result<(), String> {
    let exe = env::current_exe().map_err(|e| e.to_string())?;
    let mut failures = 0;
    for file in &files {
        let output = Command::new(&exe).arg("run").arg(file).output().map_err(|e| e.to_string())?;
        let mut passed = output.status.success();
        let fixture = file.with_extension("expected.txt");
        if fixture.is_file() && passed {
            let expected =
                fs::read_to_string(&fixture).map_err(|e| e.to_string())?.replace("\r\n", "\n");
            let actual = String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n");
            if actual != expected {
                passed = false;
                eprintln!("{} expected {expected:?}, received {actual:?}", file.display());
            }
        }
        if !passed {
            failures += 1;
            io::stderr().write_all(&output.stderr).map_err(|e| e.to_string())?;
        }
        println!("{} {}", if passed { "PASS" } else { "FAIL" }, file.display());
    }
    println!("{} passed, {failures} failed", files.len() - failures);
    if failures == 0 { Ok(()) } else { Err("project tests failed".into()) }
}

fn format_text(source: &str) -> String {
    use TokenKind::*;
    let tokens = BlyxLexer::new(source).tokenize();
    let mut levels = vec![(0i32, 0i32, false, false); source.lines().count().max(1)];
    for t in &tokens {
        if matches!(t.kind, Eof) {
            continue;
        }
        let line = t.span.line - 1;
        let nl = source[t.span.start..t.span.end].bytes().filter(|b| *b == b'\n').count();
        if nl != 0 {
            for level in levels.iter_mut().skip(line).take(nl + 1) {
                level.3 = true;
            }
        }
        let state = &mut levels[line];
        let closing = matches!(t.kind, RBrace | RParen | RBrack);
        if closing && !state.2 {
            state.0 += 1;
        }
        if !closing {
            state.2 = true;
        }
        state.1 += match t.kind {
            LBrace | LParen | LBrack => 1,
            RBrace | RParen | RBrack => -1,
            _ => 0,
        };
    }
    let mut depth = 0i32;
    let mut result = String::new();
    for (row, original) in source.split_inclusive('\n').enumerate() {
        let (leading, delta, has_token, protected) = levels[row];
        if protected || (!has_token && leading == 0) {
            // Untokenized interior block comments and multiline literals retain their bytes.
            result.push_str(original);
        } else {
            result.push_str(&"    ".repeat((depth - leading).max(0) as usize));
            result.push_str(original.trim());
            result.push('\n');
        }
        depth = (depth + delta).max(0);
    }
    result
}

fn format_files(files: Vec<PathBuf>, check: bool) -> Result<(), String> {
    let mut dirty = Vec::new();
    for file in files {
        let source = fs::read_to_string(&file).map_err(|e| e.to_string())?;
        let mut parser = blyx_parser::BlyxParser::new(&source);
        parser.parse_file(&file.to_string_lossy());
        if parser.has_errors() {
            return Err(format!("{} has syntax errors; run blyx check", file.display()));
        }
        let formatted = format_text(&source);
        if formatted == source {
            continue;
        }
        if check {
            dirty.push(file.display().to_string());
            continue;
        }
        let dest = file.canonicalize().map_err(|e| e.to_string())?;
        let mut tmp =
            tempfile::NamedTempFile::new_in(dest.parent().unwrap()).map_err(|e| e.to_string())?;
        tmp.as_file()
            .set_permissions(dest.metadata().map_err(|e| e.to_string())?.permissions())
            .map_err(|e| e.to_string())?;
        tmp.write_all(formatted.as_bytes()).map_err(|e| e.to_string())?;
        tmp.persist(&dest).map_err(|e| e.error.to_string())?;
        println!("Formatted {}", file.display());
    }
    if dirty.is_empty() {
        Ok(())
    } else {
        Err(format!("formatting required:\n{}", dirty.join("\n")))
    }
}

fn docs(files: Vec<PathBuf>) -> Result<(), String> {
    let root = project_root().unwrap_or(env::current_dir().map_err(|e| e.to_string())?);
    let mut md = String::from("# Blyx API reference\n");
    for file in files {
        let source = fs::read_to_string(&file).map_err(|e| e.to_string())?;
        let ast = super::parse_source(file.to_str().ok_or("source path is not UTF-8")?);
        let display = file.strip_prefix(&root).unwrap_or(&file);
        for item in &ast.items {
            if let Item::Fn(f) | Item::Function(f) = item {
                if !f.is_pub {
                    continue;
                }
                let sig = &source[f.span.start..f.body.span.start];
                md.push_str(&format!(
                    "\n## {}\n\nSource: {}\n\n```blyx\npub {}\n```\n",
                    f.name,
                    display.display(),
                    sig.trim()
                ));
            }
        }
    }
    let dir = root.join("target/doc");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    fs::write(dir.join("index.md"), md).map_err(|e| e.to_string())?;
    println!("Generated {}", dir.join("index.md").display());
    Ok(())
}

fn nest(command: &str, args: &[String]) -> Result<(), String> {
    let exe = env::current_exe().map_err(|e| e.to_string())?;
    let sibling = exe.with_file_name(format!("nest{}", env::consts::EXE_SUFFIX));
    let program = if sibling.is_file() {
        sibling
    } else {
        let file = format!("nest{}", env::consts::EXE_SUFFIX);
        env::split_paths(&env::var_os("PATH").unwrap_or_default())
            .filter(|p| p.is_absolute()).map(|p| p.join(&file)).find(|p| p.is_file())
            .ok_or("install the official Nest CLI alongside blyx or on PATH: https://nest.blyx-lang.space/")?
    };
    let mut process = Command::new(program);
    if matches!(command, "add" | "install") {
        process.current_dir(project_root()?);
    }
    let status = process.arg(command).args(args).status().map_err(|e| e.to_string())?;
    if !status.success() {
        std::process::exit(status.code().unwrap_or(1));
    }
    Ok(())
}

pub fn dispatch(args: &[String]) -> Result<ExitCode, String> {
    let cmd = args.first().map(String::as_str).unwrap_or("help");
    let tail = args.get(1..).unwrap_or_default();
    match (cmd, tail) {
        ("help" | "-h" | "--help", []) => usage(),
        ("--version" | "-V", []) => println!("blyx {}", env!("CARGO_PKG_VERSION")),
        ("new", [name]) => new_project(name)?,
        ("run", args) => run(args)?,
        ("check", [] | [_]) => {
            let p = if let Some(file) = tail.first() { PathBuf::from(file) } else { entry()? };
            super::cmd_check(&[p.to_string_lossy().into_owned()]);
        }
        ("build", args) => {
            let mut options = args.to_vec();
            let mut value = false;
            let has_file = options.iter().any(|s| {
                if value {
                    value = false;
                    return false;
                }
                if matches!(s.as_str(), "-o" | "--backend" | "--target" | "--linker") {
                    value = true;
                    return false;
                }
                !s.starts_with('-')
            });
            if !has_file {
                options.insert(0, entry()?.to_string_lossy().into_owned());
            }
            super::cmd_build(&options);
        }
        ("test", [] | [_]) => tests(sources(tail.first(), true)?)?,
        ("fmt", args) => {
            let mut check = false;
            let mut file = None;
            for arg in args {
                if arg == "--check" && !check {
                    check = true;
                } else if !arg.starts_with('-') && file.is_none() {
                    file = Some(arg);
                } else {
                    return Err("usage: blyx fmt [--check] [file.blyx]".into());
                }
            }
            format_files(sources(file, false)?, check)?;
        }
        ("doc", [] | [_]) => docs(sources(tail.first(), false)?)?,
        ("add" | "install" | "publish", args) => nest(cmd, args)?,
        ("explain", [code]) => println!(
            "{}",
            super::diagnostics::explain(code)
                .ok_or_else(|| format!("unknown diagnostic code {code}"))?
        ),
        ("lsp", []) => blyxc::language_server::serve().map_err(|e| e.to_string())?,
        ("dap", []) => blyxc::debug_adapter::serve().map_err(|e| e.to_string())?,
        _ => return Err(format!("invalid command or arguments: {cmd}; run blyx help")),
    }
    Ok(ExitCode::SUCCESS)
}
