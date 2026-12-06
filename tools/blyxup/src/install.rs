use std::fs::{self, File};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tempfile::{NamedTempFile, tempdir_in};

use crate::{Error, Result, fail, release};

pub fn exe(stem: &str) -> String {
    format!("{stem}{}", std::env::consts::EXE_SUFFIX)
}

pub fn atomic_write(path: &Path, bytes: &[u8], executable: bool) -> Result<()> {
    let mut temp = NamedTempFile::new_in(path.parent().ok_or("missing destination parent")?)?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    if executable {
        set_executable(temp.path())?;
    }
    temp.persist(path)?;
    Ok(())
}

#[cfg(unix)]
fn set_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))?;
    Ok(())
}
#[cfg(not(unix))]
fn set_executable(_: &Path) -> Result<()> {
    Ok(())
}

fn member_path(name: &str) -> Result<PathBuf> {
    let path = Path::new(name.trim_start_matches("./"));
    if path.as_os_str().is_empty()
        || name.contains(['\\', ':'])
        || !path.components().all(|p| matches!(p, Component::Normal(_)))
    {
        return fail(format!("invalid archive member {name:?}"));
    }
    Ok(path.to_owned())
}

fn extract(archive: &Path, dest: &Path) -> Result<()> {
    let tar = if cfg!(windows) { "tar.exe" } else { "tar" };
    let listed = Command::new(tar)
        .arg("-tf")
        .arg(archive)
        .output()
        .map_err(|e| Error::other(format!("could not start archive reader tar: {e}")))?;
    if !listed.status.success() {
        return fail("tar could not list the release archive");
    }
    for name in std::str::from_utf8(&listed.stdout)?.lines() {
        if name == "." || name.ends_with('/') {
            continue;
        }
        let relative = member_path(name)?;
        let target = dest.join(&relative);
        fs::create_dir_all(target.parent().ok_or("invalid archive path")?)?;
        let leaf = relative.file_name().and_then(|s| s.to_str()).ok_or("invalid filename")?;
        // Each member is streamed into a regular file created by us. Archive entries
        // never create device nodes, symlinks or hard links in the installation tree.
        let sink = File::create_new(&target)?;
        let extracted = Command::new(tar)
            .arg("-xOf")
            .arg(archive)
            .arg("--")
            .arg(name)
            .stdout(Stdio::from(sink))
            .status()?;
        if !extracted.success() {
            return fail(format!("could not extract {name}"));
        }
        if matches!(leaf, "blyx" | "blyxc" | "blyxup" | "blyxc-selfhost" | "nest") {
            set_executable(&target)?;
        }
    }
    Ok(())
}

fn install_proxies(home: &Path) -> Result<()> {
    let dir = home.join("bin");
    fs::create_dir_all(&dir)?;
    let bytes = fs::read(std::env::current_exe()?)?;
    let digest = format!("{:x}", Sha256::digest(&bytes));
    let stamp = dir.join(".blyxup-sha256");
    let recorded = fs::read_to_string(&stamp).unwrap_or_default();
    let mut to_copy = Vec::new();
    for name in ["blyxup", "blyx", "blyxc", "nest"] {
        let target = dir.join(exe(name));
        match fs::symlink_metadata(&target) {
            Ok(meta) if meta.file_type().is_file() => {
                let existing = format!("{:x}", Sha256::digest(fs::read(&target)?));
                if existing == digest {
                    continue;
                }
                if existing != recorded.trim() {
                    return fail(format!(
                        "{} already contains an unmanaged executable",
                        target.display()
                    ));
                }
            }
            Ok(_) => return fail(format!("{} is not a managed executable", target.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.into()),
        }
        to_copy.push(target);
    }
    for target in to_copy {
        atomic_write(&target, &bytes, true)?;
    }
    atomic_write(&stamp, digest.as_bytes(), false)
}

pub fn installed(home: &Path, tag: &str) -> bool {
    if release::channel(tag).is_none() {
        return false;
    }
    let root = home.join("toolchains").join(tag);
    fs::read(root.join(".blyxup.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .is_some_and(|r| {
            r["tag"] == tag
                && r["nest_version"] == release::NEST_VERSION
                && root.join(exe("blyxc")).is_file()
                && root.join("nest-dist").join(exe("nest")).is_file()
        })
}

pub fn install(home: &Path, request: &str) -> Result<()> {
    let toolchains = home.join("toolchains");
    fs::create_dir_all(&toolchains)?;
    let download = tempdir_in(&toolchains)?;
    let tag = release::resolve_tag(request, download.path())?;
    let root = toolchains.join(&tag);
    if !installed(home, &tag) {
        if root.exists() {
            return fail(format!("{} is not a complete managed toolchain", root.display()));
        }
        let (os, arch) = (std::env::consts::OS, std::env::consts::ARCH);
        let (_, nest_target, ext) = release::platform(os, arch)?;
        let compiler_file = release::compiler_asset(&tag, os, arch)?;
        let (compiler, compiler_sha) =
            release::archive(release::COMPILER, &tag, &compiler_file, download.path())?;
        let nest_version = release::NEST_VERSION;
        let nest_file = format!("nest-{nest_version}-{nest_target}{ext}");
        let (nest, nest_sha) = release::archive(
            release::NEST,
            &format!("v{nest_version}"),
            &nest_file,
            download.path(),
        )?;
        let stage = tempdir_in(&toolchains)?;
        extract(&compiler, stage.path())?;
        let nest_dir = stage.path().join("nest-dist");
        fs::create_dir(&nest_dir)?;
        extract(&nest, &nest_dir)?;
        let checked = Command::new(stage.path().join(exe("blyxc"))).arg("--version").output()?;
        let banner = std::str::from_utf8(&checked.stdout)?.trim();
        let compiler_version = banner.strip_prefix("blyxc ").filter(|v| !v.is_empty());
        let Some(compiler_version) = compiler_version.filter(|_| checked.status.success()) else {
            return fail("downloaded compiler failed its version check");
        };
        if !nest_dir.join(exe("nest")).is_file()
            || !nest_dir.join("libexec/nest/publish.py").is_file()
        {
            return fail("Nest archive is missing its executable or publishing helper");
        }
        let mut receipt = json!({"tag":tag, "channel":release::channel(&tag),
            "compiler_version":compiler_version, "compiler_file":compiler_file, "compiler_sha256":compiler_sha,
            "nest_version":nest_version,"nest_file":nest_file,"nest_sha256":nest_sha});
        if let Some(date) = tag.strip_prefix("nightly-") {
            let metadata: Value =
                serde_json::from_slice(&fs::read(stage.path().join("RELEASE.json"))?)?;
            receipt["source_commit"] =
                release::nightly_source_commit(&metadata, date, compiler_version)?.into();
        }
        fs::write(stage.path().join(".blyxup.json"), serde_json::to_vec_pretty(&receipt)?)?;
        if let Err(e) = fs::rename(stage.path(), &root) {
            // Another installer may atomically publish this same complete version.
            if !installed(home, &tag) {
                return Err(e.into());
            }
        }
    }
    install_proxies(home)?;
    activate(home, &tag)?;
    println!("Blyx {tag} is active. Add {} to PATH.", home.join("bin").display());
    Ok(())
}

pub fn activate(home: &Path, tag: &str) -> Result<()> {
    if !installed(home, tag) {
        return fail(format!("toolchain {tag} is not installed"));
    }
    atomic_write(&home.join("active"), tag.as_bytes(), false)
}

pub fn command_path(home: &Path, tag: &str, tool: &str) -> Result<PathBuf> {
    if !installed(home, tag) {
        return fail(format!("toolchain {tag} is not installed"));
    }
    if !matches!(tool, "blyx" | "blyxc" | "nest") {
        return fail("choose blyx, blyxc or nest");
    }
    let root = home.join("toolchains").join(tag);
    if tool == "nest" {
        return Ok(root.join("nest-dist").join(exe("nest")));
    }
    let path = root.join(exe(tool));
    if tool == "blyx" && !path.exists() {
        return Ok(root.join(exe("blyxc")));
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn extraction_confines_members_to_the_stage() {
        for name in ["../compiler", "./../outside", "/tmp/blyxc", "C:/blyxc", "a\\b"] {
            assert!(member_path(name).is_err(), "{name}");
        }
        assert_eq!(
            member_path("./libexec/nest/publish.py").unwrap(),
            Path::new("libexec/nest/publish.py")
        );
    }
}
