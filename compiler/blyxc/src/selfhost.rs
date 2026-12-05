use std::path::Path;

#[cfg(all(target_arch = "x86_64", any(target_os = "windows", target_os = "linux")))]
pub fn build(inputs: &[&Path], output: &Path) -> Result<(), String> {
    use std::{fs, process::Command};
    #[cfg(target_os = "windows")]
    const COMPILER: &[u8] = include_bytes!("../bootstrap/prebuilt/windows-x86_64.bin");
    #[cfg(target_os = "linux")]
    const COMPILER: &[u8] = include_bytes!("../bootstrap/prebuilt/linux-x86_64.bin");

    if let Ok(dest) = output.canonicalize() {
        for input in inputs {
            if input.canonicalize().map_err(|e| e.to_string())? == dest {
                return Err("output path would replace a source file".into());
            }
        }
    }
    let out_dir = output.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let stage = tempfile::tempdir_in(out_dir).map_err(|e| e.to_string())?;
    let suffix = std::env::consts::EXE_SUFFIX;
    let name = format!("blyxc-selfhost{suffix}");
    let sibling = std::env::current_exe()
        .and_then(|p| p.canonicalize())
        .map_err(|e| format!("could not locate the compiler: {e}"))?
        .with_file_name(&name);
    // Cargo installs the driver alone. Its embedded component comes from the
    // same byte-verified self-build as the sibling in binary distributions.
    let compiler = if fs::read(&sibling).is_ok_and(|bytes| bytes == COMPILER) {
        sibling
    } else {
        let embedded = stage.path().join(&name);
        fs::write(&embedded, COMPILER).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&embedded, fs::Permissions::from_mode(0o700))
                .map_err(|e| e.to_string())?;
        }
        embedded
    };
    let built = stage.path().join(format!("program{suffix}"));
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
    fs::rename(&built, output).map_err(|e| format!("could not install {}: {e}", output.display()))
}

#[cfg(not(all(target_arch = "x86_64", any(target_os = "windows", target_os = "linux"))))]
pub fn build(_: &[&Path], _: &Path) -> Result<(), String> {
    Err("the self-hosted backend is available on Windows x86-64 and Linux x86-64".into())
}
