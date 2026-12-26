//! Windows application firewall rules are scoped to a full executable path.
//! RustyFiles replaces the version directory at every upgrade. Its add-on root
//! survives upgrades and is removed with the package, including this private copy.
use crate::backend::HELPER;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_REPARSE_POINT, FILE_SHARE_READ};

#[derive(Deserialize)]
struct Installed {
    version: String,
    exe: String,
}

fn regular(meta: &fs::Metadata) -> bool {
    meta.is_file() && meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0
}

fn read_only(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ.0)
        .open(path)
}

fn matches_package(file: &mut File, bytes: &[u8]) -> io::Result<bool> {
    if file.metadata()?.len() != bytes.len() as u64 {
        return Ok(false);
    }
    let mut buffer = [0; 32768];
    for part in bytes.chunks(buffer.len()) {
        file.read_exact(&mut buffer[..part.len()])?;
        if part != &buffer[..part.len()] {
            return Ok(false);
        }
    }
    Ok(true)
}

// Hold a read-only handle through CreateProcess. No write or replacement between
// verification and launch. Only the installed package supplies executable bytes.
pub struct Helper {
    pub path: PathBuf,
    _lock: File,
}
pub fn prepare(panel: &Path) -> Result<Helper> {
    let source = panel.with_file_name(HELPER);
    let version_dir = panel.parent().context("Missing application directory")?;
    let package = version_dir
        .parent()
        .filter(|p| p.file_name().is_some_and(|s| s == "rfquickshare"));
    let Some(package) = package.filter(|p| p.join("installed.json").is_file()) else {
        return Ok(Helper {
            _lock: read_only(&source)?,
            path: source,
        });
    };
    let installed: Installed = serde_json::from_slice(&fs::read(package.join("installed.json"))?)?;
    // RustyFiles can start a shortcut via its "current" junction. Resolve it
    // once, then read the helper only from the verified version directory.
    let active = package.join(&installed.version);
    let version_dir = if version_dir.file_name().is_some_and(|s| s.eq_ignore_ascii_case("current")) {
        ensure!(
            installed.version.split('.').all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
                && fs::canonicalize(version_dir)? == fs::canonicalize(&active)?,
            "The Quick Share shortcut no longer points to the installed version"
        );
        active.as_path()
    } else {
        version_dir
    };
    ensure!(
        installed.exe == "rfquickshare.exe"
            && panel.file_name().is_some_and(|s| s == "rfquickshare.exe")
            && version_dir.file_name().and_then(|v| v.to_str()) == Some(installed.version.as_str()),
        "The installed Quick Share version changed. Reopen the add-on."
    );
    for dir in [package, version_dir] {
        ensure!(
            fs::symlink_metadata(dir)?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0,
            "Unexpected linked package directory"
        );
    }
    let source = version_dir.join(HELPER);
    ensure!(
        regular(&fs::symlink_metadata(&source)?),
        "Missing or linked Quick Share helper"
    );
    let mut bytes = Vec::new();
    read_only(&source)?.read_to_end(&mut bytes)?;
    ensure!(!bytes.is_empty(), "Empty Quick Share helper");
    let path = package.join(HELPER);
    match fs::symlink_metadata(&path) {
        Ok(meta) => {
            ensure!(regular(&meta), "Unexpected linked Quick Share runtime");
            let mut file = read_only(&path)?;
            if matches_package(&mut file, &bytes)? {
                return Ok(Helper { path, _lock: file });
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    // A failed upgrade leaves the previous file intact. Never run stale bytes
    // or fall back to a versioned path that would trigger another prompt.
    let mut tmp = tempfile::NamedTempFile::new_in(package)?;
    tmp.write_all(&bytes)?;
    tmp.as_file().sync_all()?;
    drop(
        tmp.persist(&path)
            .context("Cannot update the Quick Share runtime")?,
    );
    let mut file = read_only(&path)?;
    ensure!(
        matches_package(&mut file, &bytes)?,
        "Quick Share helper mismatch"
    );
    Ok(Helper { path, _lock: file })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn install(parent: &Path, version: &str, data: &[u8]) -> PathBuf {
        let dir = parent.join("rfquickshare");
        let target = dir.join(version);
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join(HELPER), data).unwrap();
        fs::write(
            dir.join("installed.json"),
            serde_json::json!({"version":version,"exe":"rfquickshare.exe"}).to_string(),
        )
        .unwrap();
        target.join("rfquickshare.exe")
    }
    #[test]
    fn current_shortcut_requires_the_installed_version() {
        let t = tempfile::tempdir().unwrap();
        let panel = install(t.path(), "0.6.0", b"verified");
        let version = panel.parent().unwrap();
        let alias = version.with_file_name("current");
        let status = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command",
                "$ErrorActionPreference='Stop'; New-Item -ItemType Junction -Path $env:RFQS_LINK -Target $env:RFQS_TARGET | Out-Null"])
            .env("RFQS_LINK", &alias)
            .env("RFQS_TARGET", version)
            .status().unwrap();
        assert!(status.success());
        let shortcut = alias.join("rfquickshare.exe");
        assert_eq!(fs::read(prepare(&shortcut).unwrap().path).unwrap(), b"verified");
        install(t.path(), "0.6.1", b"new");
        assert!(prepare(&shortcut).is_err());
        fs::remove_dir(&alias).unwrap();
    }

    #[test]
    fn one_path_after_restart_and_upgrade() {
        let t = tempfile::tempdir().unwrap();
        let first = install(t.path(), "1.0", b"old");
        let stable = prepare(&first).unwrap().path;
        assert_eq!(stable, t.path().join("rfquickshare").join(HELPER));
        assert_eq!(prepare(&first).unwrap().path, stable);
        let next = install(t.path(), "1.1", b"new");
        assert!(prepare(&first).is_err());
        assert_eq!(prepare(&next).unwrap().path, stable);
        assert_eq!(fs::read(&stable).unwrap(), b"new");
        fs::write(&stable, b"bad").unwrap();
        assert_eq!(prepare(&next).unwrap().path, stable);
        assert_eq!(fs::read(&stable).unwrap(), b"new");
        fs::remove_file(next.with_file_name(HELPER)).unwrap();
        assert!(prepare(&next).is_err());
    }
    #[test]
    #[ignore = "requires a built helper via RFQS_TEST_HELPER"]
    fn packaged_program_starts_at_the_same_path_across_upgrades() {
        let t = tempfile::tempdir().unwrap();
        let data = fs::read(std::env::var_os("RFQS_TEST_HELPER").unwrap()).unwrap();
        let stable = t.path().join("rfquickshare").join(HELPER);
        for version in ["0.3.1", "0.3.1", "0.3.2"] {
            let panel = install(t.path(), version, &data);
            let helper = prepare(&panel).unwrap();
            assert_eq!(helper.path, stable);
            // No discovery or listening socket, even on a clean Windows profile.
            let output = std::process::Command::new(&helper.path)
                .arg("--protocol-version")
                .output()
                .unwrap();
            assert!(output.status.success());
            assert_eq!(
                String::from_utf8_lossy(&output.stdout).trim(),
                crate::backend::VERSION.to_string()
            );
        }
    }

    #[test]
    fn portable_uses_original_and_locked_upgrade_fails_closed() {
        let t = tempfile::tempdir().unwrap();
        let local = t.path().join(HELPER);
        fs::write(&local, b"portable").unwrap();
        assert_eq!(
            prepare(&t.path().join("rfquickshare.exe")).unwrap().path,
            local
        );
        let old = install(t.path(), "1.0", b"old");
        let active = prepare(&old).unwrap();
        let new = install(t.path(), "1.1", b"new");
        assert!(prepare(&new).is_err());
        assert_eq!(fs::read(&active.path).unwrap(), b"old");
        drop(active);
        assert!(prepare(&new).is_ok());
    }
}
