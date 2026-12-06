//! Opt-in cache for pure backends. Externally linked programs still invoke the linker.
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn file_digest(path: &Path) -> io::Result<String> {
    let mut input = fs::File::open(path)?;
    let mut hash = Sha256::new();
    io::copy(&mut input, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()))
}

/// Replace in place. Windows may briefly keep its last executed image open after it exits.
pub(super) fn install_executable(staged: &Path, output: &Path) -> Result<(), String> {
    #[cfg(windows)]
    for delay in [10, 25, 50, 100, 200, 400, 600] {
        match fs::rename(staged, output) {
            Ok(()) => return Ok(()),
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32 | 33)) => {
                std::thread::sleep(std::time::Duration::from_millis(delay));
            }
            Err(e) => return Err(format!("cannot install {}: {e}", output.display())),
        }
    }
    fs::rename(staged, output).map_err(|e| format!("cannot install {}: {e}", output.display()))
}

pub(super) struct Cache {
    dir: PathBuf,
}

impl Cache {
    pub(super) fn new(output: &Path) -> Result<Self, String> {
        let parent =
            output.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let name = output.file_name().ok_or("expected an output filename")?;
        // The parent fixes the containing directory; hash the filename to keep paths short.
        let dir = parent.join(".blyx-build").join(&digest(name.as_encoded_bytes())[..16]);
        fs::create_dir_all(&dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
        Ok(Self { dir })
    }

    pub(super) fn tool_key(
        &self,
        backend: &str,
        target: &str,
        parts: &[&[u8]],
    ) -> Result<String, String> {
        let compiler = std::env::current_exe().map_err(|e| e.to_string())?;
        let mut hash = Sha256::new();
        for piece in [
            backend.as_bytes(),
            target.as_bytes(),
            file_digest(&compiler).map_err(|e| e.to_string())?.as_bytes(),
        ]
        .into_iter()
        .chain(parts.iter().copied())
        {
            hash.update((piece.len() as u64).to_le_bytes());
            hash.update(piece);
        }
        Ok(format!("{:x}", hash.finalize()))
    }

    pub(super) fn rustc_dir(&self, target: &str, linker: Option<&str>) -> PathBuf {
        let variant = digest(format!("{target}\0{}", linker.unwrap_or("")).as_bytes());
        self.dir.join(format!("rustc-{}", &variant[..16]))
    }

    fn receipt(&self) -> PathBuf {
        self.dir.join("artifact.json")
    }

    pub(super) fn fresh(&self, output: &Path, key: &str) -> bool {
        let Ok(bytes) = fs::read(self.receipt()) else { return false };
        let Ok([old, checksum]) = serde_json::from_slice::<[String; 2]>(&bytes) else {
            return false;
        };
        if old != key || !output.is_file() {
            return false;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if output.metadata().map_or(true, |m| m.permissions().mode() & 0o111 == 0) {
                return false;
            }
        }
        file_digest(output).is_ok_and(|actual| actual == checksum)
    }

    pub(super) fn install_pure(
        &self,
        staged: &Path,
        output: &Path,
        key: &str,
    ) -> Result<(), String> {
        // Hash the candidate before installation. Concurrent builds can interleave two renames,
        // but the next read always checks that the key AND the installed bytes match.
        let checksum = file_digest(staged).map_err(|e| e.to_string())?;
        let mut receipt = tempfile::NamedTempFile::new_in(&self.dir).map_err(|e| e.to_string())?;
        let encoded = serde_json::to_vec(&[key, checksum.as_str()]).map_err(|e| e.to_string())?;
        receipt.write_all(&encoded).map_err(|e| e.to_string())?;
        receipt.flush().map_err(|e| e.to_string())?;
        install_executable(staged, output)?;
        if let Err(error) = receipt.persist(self.receipt()) {
            // The executable was installed. A future build can safely make a new receipt.
            eprintln!("incremental: could not save artifact receipt: {error}");
        }
        Ok(())
    }
}
