use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{Error, Result, fail};

pub const COMPILER: &str = "Rahulchaube1/blyxxxx";
pub const NEST: &str = "Rahulchaube1/blyx-nest";
pub const NEST_VERSION: &str = "0.2.0";

pub fn version(s: &str) -> Option<(u64, u64, u64)> {
    let mut parts = s.split('.');
    let mut part = || {
        let n = parts.next()?;
        if n.len() > 1 && n.starts_with('0') || !n.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        n.parse::<u64>().ok()
    };
    let result = (part()?, part()?, part()?);
    parts.next().is_none().then_some(result)
}

pub fn channel(tag: &str) -> Option<&'static str> {
    if tag.strip_prefix('v').and_then(version).is_some() {
        Some("stable")
    } else if tag.strip_prefix("direct-v").and_then(version).is_some() {
        Some("direct")
    } else if tag == "nightly"
        || tag.strip_prefix("nightly-").is_some_and(|date| {
            date.len() == 10
                && date
                    .bytes()
                    .enumerate()
                    .all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() })
        })
    {
        Some("nightly")
    } else {
        None
    }
}

pub fn selector(input: &str) -> Result<(String, Option<String>)> {
    if matches!(input, "stable" | "direct" | "nightly") {
        return Ok((input.into(), None));
    }
    let tag = if version(input).is_some() {
        format!("v{input}")
    } else if let Some(v) = input.strip_prefix("direct@") {
        format!("direct-v{v}")
    } else {
        input.to_owned()
    };
    match channel(&tag) {
        Some(track) => Ok((track.to_owned(), Some(tag))),
        None => fail(
            "expected stable, direct, nightly, a release version such as 0.5.0, or direct@0.6.0",
        ),
    }
}

fn download(url: &str, path: &Path) -> Result<()> {
    // Ignore user curl configuration. No GitHub or registry credentials are needed.
    let fetched = Command::new(if cfg!(windows) { "curl.exe" } else { "curl" })
        .args([
            "-q",
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--retry",
            "2",
            "--connect-timeout",
            "15",
            "--max-time",
            "120",
            "--user-agent",
            "blyxup/0.1",
            "--output",
        ])
        .arg(path)
        .arg(url)
        .status()
        .map_err(|e| Error::other(format!("could not start HTTPS downloader curl: {e}")))?;
    if !fetched.success() {
        return fail(format!("download failed for {url}"));
    }
    Ok(())
}

pub fn resolve_tag(request: &str, scratch: &Path) -> Result<String> {
    let (track, tag) = selector(request)?;
    if let Some(tag) = tag {
        return Ok(tag);
    }
    // The canonical repo also publishes many editor-only tags. Follow each page
    // until a real compiler release in this channel is found.
    let info = scratch.join("releases.json");
    for page in 1.. {
        download(
            &format!("https://api.github.com/repos/{COMPILER}/releases?per_page=100&page={page}"),
            &info,
        )?;
        let rows: Vec<Value> = serde_json::from_slice(&std::fs::read(&info)?)?;
        for release in &rows {
            let tag = release["tag_name"].as_str().unwrap_or_default();
            if release["draft"] == false
                && channel(tag) == Some(track.as_str())
                && (track == "nightly" || release["prerelease"] == false)
            {
                return Ok(tag.to_owned());
            }
        }
        if rows.len() < 100 {
            break;
        }
    }
    fail(format!("no downloadable {track} compiler release has been published"))
}

pub fn platform(os: &str, arch: &str) -> Result<(&'static str, &'static str, &'static str)> {
    match (os, arch) {
        ("windows", "x86_64") => Ok(("x86_64-pc-windows-msvc", "windows-amd64", ".zip")),
        ("linux", "x86_64") => Ok(("x86_64-unknown-linux-gnu", "linux-amd64", ".tar.gz")),
        ("linux", "aarch64") => Ok(("aarch64-unknown-linux-gnu", "linux-arm64", ".tar.gz")),
        ("macos", "x86_64") => Ok(("x86_64-apple-darwin", "darwin-amd64", ".tar.gz")),
        ("macos", "aarch64") => Ok(("aarch64-apple-darwin", "darwin-arm64", ".tar.gz")),
        _ => fail(format!("no supported Blyx download target for {os}/{arch}")),
    }
}

pub fn compiler_asset(tag: &str, os: &str, arch: &str) -> Result<String> {
    let (triple, _, ext) = platform(os, arch)?;
    if channel(tag) == Some("direct") {
        if !matches!(os, "linux" | "windows") || arch != "x86_64" {
            return fail("standalone Direct is available for Linux x64 and Windows x64");
        }
        return Ok(format!("blyxc-direct-{os}-x86_64{ext}"));
    }
    Ok(format!("blyx-{tag}-{triple}{ext}"))
}

/// Bind the extracted publicly checksummed archive to its compiler banner and immutable tag.
pub fn nightly_source_commit<'a>(metadata: &'a Value, date: &str, banner: &str) -> Result<&'a str> {
    let tag = format!("nightly-{date}");
    let suffix = format!("-nightly.{}", date.replace('-', ""));
    let source = metadata["sourceCommit"].as_str().unwrap_or("");
    if metadata["tag"] != tag
        || metadata["channel"] != "nightly"
        || metadata["compilerVersion"] != banner
        || banner.strip_suffix(&suffix).and_then(version).is_none()
        || source.len() != 40
        || !source.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return fail(format!("compiler identity does not match {tag}"));
    }
    Ok(source)
}

fn manifest_digest(contents: &str, filename: &str) -> Result<String> {
    let mut found = None;
    for line in contents.lines() {
        let mut fields = line.split_whitespace();
        let (Some(digest), Some(name)) = (fields.next(), fields.next()) else { continue };
        if name.trim_start_matches('*') != filename {
            continue;
        }
        if found.is_some()
            || fields.next().is_some()
            || digest.len() != 64
            || !digest.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return fail(format!("invalid or duplicate SHA-256 entry for {filename}"));
        }
        found = Some(digest.to_ascii_lowercase());
    }
    found.ok_or_else(|| {
        Error::other(format!("{filename} is absent from this release's SHA256SUMS")).into()
    })
}

pub fn archive(
    owner_repo: &str,
    tag: &str,
    filename: &str,
    scratch: &Path,
) -> Result<(PathBuf, String)> {
    let base = format!("https://github.com/{owner_repo}/releases/download/{tag}");
    let sums = scratch.join("SHA256SUMS");
    download(&format!("{base}/SHA256SUMS"), &sums)?;
    let digest = manifest_digest(&std::fs::read_to_string(sums)?, filename)?;
    let path = scratch.join(filename);
    download(&format!("{base}/{filename}"), &path)?;
    if format!("{:x}", Sha256::digest(std::fs::read(&path)?)) != digest {
        return fail(format!("SHA-256 mismatch for {filename}"));
    }
    Ok((path, digest))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dated_nightly_receipt_matches_the_actual_binary() {
        let the_sha = "0123456789abcdef0123456789abcdef01234567";
        let data = serde_json::json!({"tag": "nightly-2026-12-06", "channel":"nightly",
            "compilerVersion":"0.6.0-nightly.20261206", "sourceCommit": the_sha});
        assert_eq!(
            nightly_source_commit(&data, "2026-12-06", "0.6.0-nightly.20261206").unwrap(),
            the_sha
        );
        assert!(nightly_source_commit(&data, "2026-12-05", "0.6.0-nightly.20261206").is_err());
        assert!(nightly_source_commit(&data, "2026-12-06", "0.6.0").is_err());
        assert!(nightly_source_commit(&serde_json::json!({}), "2026-12-06", "0.6.0").is_err());
        assert_eq!(
            compiler_asset("nightly-2026-12-06", "linux", "x86_64").unwrap(),
            "blyx-nightly-2026-12-06-x86_64-unknown-linux-gnu.tar.gz"
        );
    }
    #[test]
    fn channels_and_targets_are_explicit() {
        assert_eq!(selector("direct@0.6.0").unwrap().1.as_deref(), Some("direct-v0.6.0"));
        assert!(selector("../0.5").is_err());
        assert!(selector("v0.05.0").is_err());
        assert!(selector("editor-v1.4.0").is_err());
        assert_eq!(channel("nightly-2026-12-06"), Some("nightly"));
        assert!(compiler_asset("direct-v0.6.0", "macos", "aarch64").is_err());
    }
    #[test]
    fn checksums_bind_one_exact_file() {
        let hex = "a".repeat(64);
        let line = format!("{hex} *compiler.zip\n");
        assert_eq!(manifest_digest(&line, "compiler.zip").unwrap(), hex);
        assert!(manifest_digest(&line, "other.zip").is_err());
        assert!(manifest_digest(&line.repeat(2), "compiler.zip").is_err());
        assert!(
            manifest_digest("d41d8cd98f00b204e9800998ecf8427e compiler.zip", "compiler.zip")
                .is_err()
        );
    }
}
