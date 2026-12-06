use std::path::Path;

#[cfg(all(target_arch = "x86_64", any(target_os = "windows", target_os = "linux")))]
fn component(stage: &Path) -> Result<std::path::PathBuf, String> {
    use std::fs;
    #[cfg(target_os = "windows")]
    const COMPILER: &[u8] = include_bytes!("../bootstrap/prebuilt/windows-x86_64.bin");
    #[cfg(target_os = "linux")]
    const COMPILER: &[u8] = include_bytes!("../bootstrap/prebuilt/linux-x86_64.bin");

    let suffix = std::env::consts::EXE_SUFFIX;
    let name = format!("blyxc-selfhost{suffix}");
    let sibling = std::env::current_exe()
        .and_then(|p| p.canonicalize())
        .map_err(|e| format!("could not locate the compiler: {e}"))?
        .with_file_name(&name);
    // Cargo installs the driver alone. Its embedded component comes from the
    // same byte-verified self-build as the sibling in binary distributions.
    if fs::read(&sibling).is_ok_and(|bytes| bytes == COMPILER) {
        Ok(sibling)
    } else {
        let embedded = stage.join(&name);
        fs::write(&embedded, COMPILER).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&embedded, fs::Permissions::from_mode(0o700))
                .map_err(|e| e.to_string())?;
        }
        Ok(embedded)
    }
}

#[cfg(all(target_arch = "x86_64", any(target_os = "windows", target_os = "linux")))]
pub fn build(inputs: &[&Path], output: &Path) -> Result<(), String> {
    use std::process::Command;
    if let Ok(dest) = output.canonicalize() {
        for input in inputs {
            if input.canonicalize().map_err(|e| e.to_string())? == dest {
                return Err("output path would replace a source file".into());
            }
        }
    }
    let out_dir = output.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let stage = tempfile::tempdir_in(out_dir).map_err(|e| e.to_string())?;
    let compiler = component(stage.path())?;
    let built = stage.path().join(format!("program{}", std::env::consts::EXE_SUFFIX));
    let result = Command::new(compiler)
        .arg("build")
        .args(inputs)
        .arg("-o")
        .arg(&built)
        .output()
        .map_err(|e| format!("could not start the self-hosted compiler: {e}"))?;
    if !result.status.success() {
        let message = format!(
            "{}{}",
            String::from_utf8_lossy(&result.stderr),
            String::from_utf8_lossy(&result.stdout)
        );
        return Err(format!(
            "self-hosted compiler exited with {}: {}",
            result.status,
            message.trim()
        ));
    }
    crate::build_cache::install_executable(&built, output)
}

#[cfg(not(all(target_arch = "x86_64", any(target_os = "windows", target_os = "linux"))))]
pub fn build(_: &[&Path], _: &Path) -> Result<(), String> {
    Err("the self-hosted backend is available on Windows x86-64 and Linux x86-64".into())
}

#[cfg(all(target_arch = "x86_64", target_os = "windows"))]
pub fn build_pdb(inputs: &[&Path], output: &Path, linker: Option<&str>) -> Result<(), String> {
    let stage = tempfile::tempdir().map_err(|e| e.to_string())?;
    let packager = stage.path().join("windows_pdb.py");
    std::fs::write(&packager, include_bytes!("../bootstrap/windows_pdb.py"))
        .map_err(|e| e.to_string())?;
    let python = std::env::var_os("BLYX_PDB_PYTHON").unwrap_or_else(|| "python".into());
    let result = std::process::Command::new(python)
        .arg("-I")
        .arg(&packager)
        .arg("--compiler")
        .arg(component(stage.path())?)
        .arg("--linker")
        .arg(linker.unwrap_or("link.exe"))
        .arg("-o")
        .arg(output)
        .arg("--")
        .args(inputs)
        .output()
        .map_err(|e| format!("Windows PDB creation requires Python 3: {e}"))?;
    if !result.status.success() {
        return Err(format!(
            "{}{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        )
        .trim()
        .to_string());
    }
    eprint!("symbols: {}", String::from_utf8_lossy(&result.stdout));
    Ok(())
}

#[cfg(not(all(target_arch = "x86_64", target_os = "windows")))]
pub fn build_pdb(_: &[&Path], _: &Path, _: Option<&str>) -> Result<(), String> {
    Err("self-hosted PDB creation requires the Windows x64 host; use --backend direct for Linux DWARF".into())
}

/// Cache explicitly listed inputs. Snapshot the exact bytes seen by the self-hosted compiler.
pub fn build_cached(
    inputs: &[&Path],
    output: &Path,
    cache: Option<&crate::build_cache::Cache>,
) -> Result<(), String> {
    let Some(cache) = cache else { return build(inputs, output) };
    let destination = output.canonicalize().ok();
    let mut sources = Vec::new();
    for input in inputs {
        let path = input.canonicalize().map_err(|e| e.to_string())?;
        if Some(&path) == destination.as_ref() {
            return Err("output path would replace a source file".into());
        }
        sources.push(std::fs::read(path).map_err(|e| e.to_string())?);
    }
    let parts: Vec<_> = sources.iter().map(Vec::as_slice).collect();
    let key = cache.tool_key("selfhost-v1", env!("BLYX_HOST_TARGET"), &parts)?;
    if cache.fresh(output, &key) {
        eprintln!("incremental: reused verified self-hosted executable");
        return Ok(());
    }
    let parent = output.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let stage = tempfile::tempdir_in(parent).map_err(|e| e.to_string())?;
    let mut paths = Vec::new();
    for (i, (input, source)) in inputs.iter().zip(sources.iter()).enumerate() {
        let dir = stage.path().join(i.to_string());
        std::fs::create_dir(&dir).map_err(|e| e.to_string())?;
        let path = dir.join(input.file_name().ok_or("expected an input filename")?);
        std::fs::write(&path, source).map_err(|e| e.to_string())?;
        paths.push(path);
    }
    let list: Vec<_> = paths.iter().map(|p| p.as_path()).collect();
    let candidate = stage.path().join(format!("program{}", std::env::consts::EXE_SUFFIX));
    build(&list, &candidate)?;
    cache.install_pure(&candidate, output, &key)
}
