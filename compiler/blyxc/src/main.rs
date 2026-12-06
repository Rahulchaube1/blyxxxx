use std::env;
use std::fs;
use std::path::Path;
use std::process::exit;

mod build_cache;
mod direct_codegen;
mod direct_elf_debug;
mod direct_opt;
mod direct_simd;
mod native;
mod project_cli;
mod selfhost;
use blyx_parser::BlyxParser;
use blyxc::DEFAULT_MAX_STEPS;
use blyxc::diagnostics;

fn print_error(message: &str) {
    if message.starts_with("error[") {
        eprintln!("{message}");
    } else {
        eprintln!("error: {message}");
    }
}

fn print_success(message: &str) {
    println!("✓ {message}");
}

fn print_usage() {
    println!("Blyx Compiler (blyxc) — v{}", blyxc::COMPILER_VERSION);
    println!("Usage: blyxc <subcommand> [args]");
    println!();
    println!("Subcommands:");
    println!("  check <file.blyx>   Parse and validate a Blyx source file");
    println!(
        "  build <file.blyx> [more.blyx ...] [-o executable] [--backend auto|direct|selfhost|rustc]"
    );
    println!("    auto      Use the hosted native backend available for this program and target");
    println!("    direct    Emit a standalone x86-64 Linux ELF; supports cross-compilation");
    println!(
        "    selfhost  Compile one or more files with the Blyx compiler on Windows or Linux x86-64"
    );
    println!("              Accepts one or more source files for its native subset");
    println!("    rustc     Lower to Rust and invoke the host Rust compiler and linker");
    println!("    --target <triple>      Select the output target (default: host)");
    println!("    --linker <path>        Use this linker for rustc or a Windows selfhost PDB");
    println!(
        "    --debuginfo            Emit native Blyx lines for direct Linux x64 or selfhost Windows x64"
    );
    println!("    --incremental          Reuse validated artifacts or rustc incremental objects");
    println!("  run <file.blyx> [--max-steps N]  Execute on the bytecode VM with bounded budget");
    println!("  native-run <file.blyx> [-- args...]  Build and execute a native program");
    println!("  new <project>       Create a minimal Blyx project");
    println!("  fmt <file.blyx>     Normalize source line endings");
    println!("  help                Print this message");
}

fn main() {
    let program = env::args_os().next().unwrap_or_default();
    let alias = Path::new(&program).file_stem().is_some_and(|p| p == "blyx");
    if alias {
        let args = env::args_os()
            .skip(1)
            .map(|a| {
                a.into_string().unwrap_or_else(|_| {
                    print_error("command arguments must be valid Unicode");
                    exit(2)
                })
            })
            .collect::<Vec<_>>();
        if let Err(error) = project_cli::dispatch(&args) {
            print_error(&error);
            exit(1);
        }
        return;
    }
    let mut raw = env::args_os().skip(1);
    if raw.next().as_deref() == Some(std::ffi::OsStr::new("native-run")) {
        cmd_native_run(raw);
    }
    let args: Vec<String> = env::args_os()
        .map(|arg| {
            arg.into_string().unwrap_or_else(|_| {
                print_error("compiler options must be valid Unicode");
                exit(2)
            })
        })
        .collect();
    if args.len() < 2 {
        print_usage();
        exit(1);
    }

    match args[1].as_str() {
        "--version" | "-V" => println!("blyxc {}", blyxc::COMPILER_VERSION),
        "lsp" => blyxc::language_server::serve().unwrap_or_else(|e| {
            print_error(&e.to_string());
            exit(1)
        }),
        "dap" => blyxc::debug_adapter::serve().unwrap_or_else(|e| {
            print_error(&e.to_string());
            exit(1)
        }),
        "--capabilities" => {
            println!("{}", serde_json::json!({"projectRun": true, "lsp":true, "dap":true}))
        }
        "project-run" => {
            if let Err(error) = project_cli::run(&args[2..]) {
                print_error(&error);
                exit(1);
            }
        }
        "check" => cmd_check(&args[2..]),
        "build" => cmd_build(&args[2..]),
        "run" => cmd_run(&args[2..]),
        "new" => cmd_new(&args[2..]),
        "fmt" => cmd_fmt(&args[2..]),
        "help" | "--help" | "-h" => print_usage(),
        command => {
            print_error(&format!("unknown subcommand '{command}'"));
            print_usage();
            exit(2);
        }
    }
}

fn input_file(args: &[String]) -> String {
    match args.first() {
        Some(path) if !path.starts_with('-') => path.clone(),
        _ => {
            print_error("no input file specified");
            exit(2);
        }
    }
}

fn read_source(path: &str) -> String {
    match fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) => {
            print_error(&format!("cannot read '{path}': {error}"));
            exit(1);
        }
    }
}

fn parse_source(path: &str) -> blyx_ast::BlyxFile {
    parse_text(path, &read_source(path))
}
fn parse_text(path: &str, source: &str) -> blyx_ast::BlyxFile {
    let mut parser = BlyxParser::with_file(source, path);
    let file = parser.parse_file(path);

    if parser.has_errors() {
        for error in parser.errors() {
            diagnostics::render(path, source, error);
        }
        exit(1);
    }

    file
}

fn cmd_check(args: &[String]) {
    let path = input_file(args);
    if !Path::new(&path).is_file() {
        print_error(&format!("file not found: {path}"));
        exit(1);
    }

    let _file = parse_source(&path);
    print_success(&format!("parsed {path} successfully"));
}

fn cmd_build(args: &[String]) {
    let mut inputs = Vec::new();
    let mut output: Option<std::path::PathBuf> = None;
    let mut backend = native::Backend::Auto;
    let mut target = env!("BLYX_HOST_TARGET");
    let mut linker = None;
    let mut incremental = false;
    let mut debuginfo = false;
    let mut idx = 0;
    while idx < args.len() {
        match args[idx].as_str() {
            "-o" if idx + 1 < args.len() => {
                output = Some(Path::new(&args[idx + 1]).to_path_buf());
                idx += 2;
            }
            "--debuginfo" | "-g" => {
                debuginfo = true;
                idx += 1;
            }
            "--incremental" => {
                incremental = true;
                idx += 1;
            }
            "--target" if idx + 1 < args.len() => {
                let value = &args[idx + 1];
                if value != "host"
                    && (!value.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
                        || !value.contains('-')
                        || !value
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.')))
                {
                    print_error("expected a target triple, for example x86_64-unknown-linux-gnu");
                    exit(2);
                }
                target = if value == "host" { env!("BLYX_HOST_TARGET") } else { value };
                idx += 2;
            }
            "--linker" if idx + 1 < args.len() => {
                linker = Some(args[idx + 1].as_str());
                idx += 2;
            }
            "--backend" if idx + 1 < args.len() => {
                backend = match args[idx + 1].as_str() {
                    "auto" => native::Backend::Auto,
                    "direct" => native::Backend::Direct,
                    "selfhost" => native::Backend::Selfhost,
                    "rustc" => native::Backend::Rustc,
                    other => {
                        print_error(&format!(
                            "unknown backend '{other}' (expected auto, direct, selfhost, or rustc)"
                        ));
                        exit(2);
                    }
                };
                idx += 2;
            }
            arg if !arg.starts_with('-') => {
                inputs.push(Path::new(arg));
                idx += 1;
            }
            _ => {
                print_error(
                    "usage: blyxc build <file.blyx> [more.blyx ...] [-o executable] [--backend auto|direct|selfhost|rustc]",
                );
                exit(2);
            }
        }
    }
    let Some(&path) = inputs.first() else {
        print_error("no input file specified");
        exit(2);
    };
    if inputs.len() != 1 && backend != native::Backend::Selfhost {
        print_error("multiple input files require --backend selfhost");
        exit(2);
    }
    for input in &inputs {
        if !input.is_file() {
            print_error(&format!("file not found: {}", input.display()));
            exit(1);
        }
    }
    let suffix = if target.contains("-windows-") {
        "exe"
    } else if target.starts_with("wasm") {
        "wasm"
    } else {
        ""
    };
    let output = output.unwrap_or_else(|| path.with_extension(suffix));
    let result = (|| -> Result<(), String> {
        if backend == native::Backend::Selfhost {
            if debuginfo
                && (target != env!("BLYX_HOST_TARGET")
                    || !cfg!(all(target_arch = "x86_64", target_os = "windows")))
            {
                return Err("self-hosted native source lines require the Windows x64 host target; use --backend direct for Linux DWARF".into());
            }
            if target != env!("BLYX_HOST_TARGET") || (linker.is_some() && !debuginfo) {
                return Err("the self-hosted backend emits the host format and links internally; choose --backend direct --target x86_64-unknown-linux-gnu or --backend rustc for cross-compilation".into());
            }
            if debuginfo {
                if incremental {
                    return Err(
                        "self-hosted Windows PDB builds require a full rebuild; omit --incremental"
                            .into(),
                    );
                }
                return selfhost::build_pdb(&inputs, &output, linker);
            }
            let cache = incremental.then(|| build_cache::Cache::new(&output)).transpose()?;
            return selfhost::build_cached(&inputs, &output, cache.as_ref());
        }
        let cache = incremental.then(|| build_cache::Cache::new(&output)).transpose()?;
        let input = path.to_str().expect("CLI paths are validated UTF-8");
        let source = read_source(input);
        let file = parse_text(input, &source);
        native::build_for(
            &file,
            path,
            &output,
            native::BuildOptions {
                backend,
                target,
                linker,
                cache: cache.as_ref(),
                debuginfo,
                source: &source,
            },
        )
    })();
    if let Err(e) = result {
        print_error(&e);
        exit(1);
    }
    print_success(&format!("built {}", output.display()));
}

fn cmd_native_run(mut args: impl Iterator<Item = std::ffi::OsString>) -> ! {
    let path = args.next().and_then(|s| s.into_string().ok()).unwrap_or_else(|| {
        print_error("usage: blyxc native-run <file.blyx> [-- args...]");
        exit(2)
    });
    if args.next().is_some_and(|s| s != "--") {
        print_error("program arguments must follow --");
        exit(2);
    }
    let result = (|| -> Result<i32, String> {
        let file = parse_source(&path);
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let bin = dir.path().join(format!("program{}", env::consts::EXE_SUFFIX));
        native::build(&file, Path::new(&path), &bin)?;
        let status =
            std::process::Command::new(bin).args(args).status().map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::process::ExitStatusExt;
            if let Some(signal) = status.signal() {
                return Ok(128 + signal);
            }
        }
        Ok(status.code().unwrap_or(1))
    })();
    exit(result.unwrap_or_else(|e| {
        print_error(&e);
        1
    }))
}

fn cmd_run(args: &[String]) {
    let path = input_file(args);
    if !Path::new(&path).is_file() {
        print_error(&format!("file not found: {path}"));
        exit(1);
    }

    let file = parse_source(&path);
    let graph = blyxc::modules::ModuleGraph::load(Path::new(&path), file).unwrap_or_else(|e| {
        print_error(&e);
        exit(1)
    });
    run_graph(&graph, &args[1..]);
}

fn run_graph(graph: &blyxc::modules::ModuleGraph, options: &[String]) {
    if graph.requires_native() {
        print_error("a transitive host standard-library import needs blyx run or blyxc native-run");
        exit(4);
    }
    let max_steps = match options {
        [] => DEFAULT_MAX_STEPS,
        [flag, value] if flag == "--max-steps" => match value.parse::<u64>() {
            Ok(value) if value > 0 => value,
            _ => {
                print_error("--max-steps requires a positive integer");
                exit(2);
            }
        },
        _ => {
            print_error("usage: blyxc run <file.blyx> [--max-steps <positive integer>]");
            exit(2);
        }
    };
    let program = graph.compile().unwrap_or_else(|e| {
        print_error(&e);
        exit(1)
    });
    match blyxc::Vm::new(&program, max_steps, std::io::stdout().lock()).run_main() {
        Ok(_) => {}
        Err(error) => {
            print_error(&format!("runtime error: {error}"));
            exit(4);
        }
    }
}

fn cmd_new(args: &[String]) {
    let name = match args.first() {
        Some(name) if !name.is_empty() && !name.starts_with('-') => name,
        _ => {
            print_error("project name required");
            exit(2);
        }
    };

    let dir = Path::new(name);
    if dir.exists() {
        print_error(&format!("directory '{name}' already exists"));
        exit(1);
    }

    if let Err(error) = fs::create_dir_all(dir.join("src")) {
        print_error(&format!("cannot create project directory: {error}"));
        exit(1);
    }

    let manifest = format!(
        "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\n"
    );
    let main_source =
        format!("// {name} — Blyx project\n\nfn main() {{\n    println!(\"Hello, Blyx!\");\n}}\n");

    if let Err(error) = fs::write(dir.join("Blyx.toml"), manifest) {
        print_error(&format!("cannot write Blyx.toml: {error}"));
        exit(1);
    }
    if let Err(error) = fs::write(dir.join("src/main.blyx"), main_source) {
        print_error(&format!("cannot write src/main.blyx: {error}"));
        exit(1);
    }

    print_success(&format!("created Blyx project '{name}'"));
}

fn cmd_fmt(args: &[String]) {
    let path = input_file(args);
    let source = read_source(&path);
    let normalized = source.replace("\r\n", "\n").replace('\r', "\n");

    if let Err(error) = fs::write(&path, normalized) {
        print_error(&format!("cannot write '{path}': {error}"));
        exit(1);
    }

    print_success(&format!("normalized {path}"));
}
