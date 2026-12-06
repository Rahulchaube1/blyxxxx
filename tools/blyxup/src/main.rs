mod install;
mod release;

use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::Error;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn fail<T>(text: impl Into<String>) -> Result<T> {
    Err(Error::other(text.into()).into())
}

const HELP: &str = "blyxup — manage verified Blyx compiler and Nest downloads
  blyxup install [stable|direct|nightly|0.5.0|direct@0.6.0]
  blyxup update [stable|direct|nightly]
  blyxup list
  blyxup default [installed-version]
  blyxup which [blyx|blyxc|nest]
  blyxup run <installed-version> [compiler arguments...]
Set BLYXUP_HOME to choose the install directory (default: ~/.blyx).";

fn root() -> Result<PathBuf> {
    let p = std::env::var_os("BLYXUP_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
                .map(|p| PathBuf::from(p).join(".blyx"))
        })
        .ok_or("set BLYXUP_HOME to a writable directory")?;
    if !p.is_absolute() {
        return fail("BLYXUP_HOME must be an absolute directory");
    }
    Ok(p)
}

fn active(home: &Path) -> Result<String> {
    let tag = fs::read_to_string(home.join("active"))
        .map_err(|_| Error::other("no active compiler; run blyxup install stable"))?;
    if !install::installed(home, &tag) {
        return fail("the configured toolchain is incomplete");
    }
    Ok(tag)
}

fn tags(home: &Path) -> Result<Vec<String>> {
    let dir = home.join("toolchains");
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut result = Vec::new();
    for entry in fs::read_dir(dir)? {
        let name = entry?.file_name();
        if let Some(tag) = name.to_str().filter(|t| install::installed(home, t)) {
            result.push(tag.to_owned());
        }
    }
    result.sort_by_cached_key(|tag| {
        let number = tag
            .strip_prefix("direct-v")
            .or_else(|| tag.strip_prefix('v'))
            .and_then(release::version);
        (release::channel(tag).unwrap_or_default(), number, tag.clone())
    });
    Ok(result)
}

fn local(home: &Path, request: &str) -> Result<String> {
    let (channel, tag) = release::selector(request)?;
    if let Some(tag) = tag {
        if install::installed(home, &tag) {
            return Ok(tag);
        }
    } else if let Some(tag) =
        tags(home)?.into_iter().rev().find(|t| release::channel(t) == Some(&channel))
    {
        return Ok(tag);
    }
    fail(format!("no installed version matches {request}"))
}

fn run_tool(home: &Path, tag: &str, name: &str, args: &[OsString]) -> Result<i32> {
    let program = install::command_path(home, tag, name)?;
    let mut cmd = Command::new(&program);
    let package = home.join("toolchains").join(tag);
    let mut paths = vec![package.clone(), package.join("nest-dist")];
    paths.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
    cmd.args(args).env("PATH", std::env::join_paths(paths)?);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        Err(cmd.exec().into())
    }
    #[cfg(not(unix))]
    {
        Ok(cmd.status()?.code().unwrap_or(1))
    }
}

fn cli() -> Result<i32> {
    let args: Vec<OsString> = std::env::args_os().collect();
    let invoked = Path::new(&args[0]).file_stem().and_then(OsStr::to_str).unwrap_or("blyxup");
    let args = &args[1..];
    if matches!(invoked, "blyx" | "blyxc" | "nest") {
        let home = root()?;
        return run_tool(&home, &active(&home)?, invoked, args);
    }
    let command = args.first().and_then(|s| s.to_str()).unwrap_or("help");
    if matches!(command, "help" | "--help" | "-h") {
        println!("{HELP}");
        return Ok(0);
    }
    if matches!(command, "--version" | "-V") {
        println!("blyxup {}", env!("CARGO_PKG_VERSION"));
        return Ok(0);
    }
    let home = root()?;
    let arg =
        args.get(1).map(|v| v.to_str().ok_or("toolchain selector must be UTF-8")).transpose()?;
    if args.len() > 2 && command != "run" {
        return fail(HELP);
    }
    match (command, arg) {
        ("install", value) => install::install(&home, value.unwrap_or("stable"))?,
        ("update", value) => {
            let current = active(&home).ok();
            let track =
                value.or_else(|| current.as_deref().and_then(release::channel)).unwrap_or("stable");
            install::install(&home, track)?;
        }
        ("list", None) => {
            let selected = active(&home).ok();
            for tag in tags(&home)? {
                println!("{} {tag}", if selected.as_ref() == Some(&tag) { "*" } else { " " });
            }
        }
        ("default", Some(value)) => install::activate(&home, &local(&home, value)?)?,
        ("default", None) => println!("{}", active(&home)?),
        ("which", value) => println!(
            "{}",
            install::command_path(&home, &active(&home)?, value.unwrap_or("blyx"))?.display()
        ),
        ("run", Some(value)) => return run_tool(&home, &local(&home, value)?, "blyx", &args[2..]),
        _ => return fail(HELP),
    }
    Ok(0)
}

fn main() -> ExitCode {
    match cli() {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("blyxup: {e}");
            ExitCode::FAILURE
        }
    }
}
