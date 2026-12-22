//! An emulator's official AppImage, from its own project's GitHub releases
//! (`KnownEmulator::official_appimage`: RPCS3's, mGBA's, Flycast's), into
//! the RomForge folder's `Emulators/`, where romforge looks for AppImages.
//! The latest release's x86-64 asset whose name ends as the table says is
//! downloaded, checked against the SHA-256 GitHub publishes for it (or,
//! for a release from before GitHub published them, mGBA's 0.10.5, against
//! the size it gives), and made executable. One of an earlier release moves
//! to `Emulators/old/` first (`update.rs` says when there is a newer one).

use std::path::{Path, PathBuf};

use crate::Error;
use crate::home::Home;
use crate::launch::{self, KnownEmulator};

/// In `Emulators/`: the AppImage an update replaced.
pub const OLD_DIR: &str = "old";

/// The biggest AppImage downloaded.
const MAX: u64 = 2 << 30;

/// Download `name`'s official AppImage into `Emulators/`. Returns where.
///
/// With `scan`, oysterAV looks at it first (before it is made executable or
/// put in place): a threat, or a scan that couldn't finish, removes the
/// download and stops the install.
pub fn install_appimage(home: &Home, name: &str, scan: bool) -> Result<PathBuf, Error> {
    let e = launch::known(name).ok_or_else(|| Error::Install(format!("no emulator named {name:?}")))?;
    let (repo, suffix) = e
        .official_appimage
        .ok_or_else(|| Error::Install(format!("{} has no official AppImage romforge knows", e.label)))?;
    let body = crate::fetch::get(&format!("https://api.github.com/repos/{repo}/releases/latest"))?;
    let release: serde_json::Value = serde_json::from_slice(&body)
        .map_err(|err| Error::Install(format!("{}'s release list: {err}", e.label)))?;
    let asset = asset(&release, suffix)
        .ok_or_else(|| Error::Install(format!("{}'s latest release has no {suffix}", e.label)))?;
    let file = asset["name"].as_str().unwrap_or_default();
    let url = asset["browser_download_url"].as_str().unwrap_or_default();
    // Only a plain name, into Emulators/ and nowhere else.
    if file.is_empty()
        || file.contains('/')
        || file.starts_with('.')
        || !url.starts_with("https://github.com/")
    {
        return Err(Error::Install(format!("{}'s release asset looks wrong", e.label)));
    }
    let digest = asset["digest"]
        .as_str()
        .and_then(|d| d.strip_prefix("sha256:"))
        .map(str::to_ascii_lowercase);
    let size = asset["size"].as_u64().filter(|&n| n > 0);
    if digest.is_none() && size.is_none() {
        return Err(Error::Install(format!(
            "{}'s release gives nothing to check it by",
            e.label
        )));
    }
    let dest = home.emulators().join(file);
    if is_current(&dest, size) {
        return Ok(dest); // the latest is there already
    }
    let part = dest.with_extension("AppImage.download");
    crate::fetch::download_to(url, &part, MAX, |_, _| {})?;
    let got = {
        use sha2::Digest;
        let mut h = sha2::Sha256::new();
        let mut f = std::fs::File::open(&part)?;
        let mut buf = vec![0u8; 1 << 20];
        loop {
            let n = std::io::Read::read(&mut f, &mut buf)?;
            if n == 0 {
                break;
            }
            h.update(&buf[..n]);
        }
        crate::hash::hex(&h.finalize())
    };
    let whole = match &digest {
        Some(d) => got == *d,
        None => std::fs::metadata(&part)?.len() == size.unwrap_or(0),
    };
    if !whole {
        let _ = std::fs::remove_file(&part);
        return Err(Error::Install(format!(
            "{file} didn't download whole (it doesn't match what GitHub gives for it)"
        )));
    }
    if scan && let Err(e) = crate::oysterav::check_download(&part, file) {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o755))?;
    }
    retire(&home.emulators(), e, suffix);
    std::fs::rename(&part, &dest)?;
    Ok(dest)
}

/// The x86-64 asset of a GitHub release whose name ends with `suffix`.
pub(super) fn asset<'a>(release: &'a serde_json::Value, suffix: &str) -> Option<&'a serde_json::Value> {
    release["assets"].as_array()?.iter().find(|a| {
        a["name"].as_str().is_some_and(|n| {
            let lower = n.to_ascii_lowercase();
            n.ends_with(suffix)
                && !["arm64", "aarch64", "armhf"]
                    .iter()
                    .any(|arch| lower.contains(arch))
        })
    })
}

/// `at` is there, and as big as the release says (Flycast's AppImage has
/// the same name in every release).
pub(super) fn is_current(at: &Path, size: Option<u64>) -> bool {
    at.metadata()
        .is_ok_and(|m| m.is_file() && size.is_none_or(|s| m.len() == s))
}

/// `e`'s official AppImages in `dir`: named as its releases name them.
pub(super) fn official_images(dir: &Path, e: &KnownEmulator, suffix: &str) -> Vec<PathBuf> {
    let prefix = e.appimage.unwrap_or(e.name).to_ascii_lowercase();
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|f| f.ok().map(|f| f.path()))
        .filter(|p| {
            p.is_file()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.to_ascii_lowercase().starts_with(&prefix) && n.ends_with(suffix))
        })
        .collect();
    found.sort();
    found
}

/// Before a newer download goes in: the ones there move to `old/`, in
/// place of the ones kept there before (one step back, never started
/// from there). What can't be moved stays.
fn retire(dir: &Path, e: &KnownEmulator, suffix: &str) {
    let now = official_images(dir, e, suffix);
    if now.is_empty() {
        return;
    }
    let old = dir.join(OLD_DIR);
    for p in official_images(&old, e, suffix) {
        let _ = std::fs::remove_file(p);
    }
    if std::fs::create_dir_all(&old).is_err() {
        return;
    }
    for p in now {
        if let Some(name) = p.file_name() {
            let _ = std::fs::rename(&p, old.join(name));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_update_keeps_only_the_one_before_in_old() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let e = launch::known("rpcs3").unwrap();
        let suffix = "_linux64.AppImage";
        let names = |d: &Path| -> Vec<String> {
            official_images(d, e, suffix)
                .iter()
                .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
                .collect()
        };
        retire(dir, e, suffix); // nothing there: no old/ made
        assert!(!dir.join(OLD_DIR).exists());
        std::fs::write(dir.join("rpcs3-v1_linux64.AppImage"), b"1").unwrap();
        std::fs::write(dir.join("RPCS3-mine.AppImage"), b"yours").unwrap();
        std::fs::write(dir.join("mGBA-0.10.5-appimage-x64.appimage"), b"m").unwrap();
        retire(dir, e, suffix);
        assert_eq!(names(&dir.join(OLD_DIR)), ["rpcs3-v1_linux64.AppImage"]);
        std::fs::write(dir.join("rpcs3-v2_linux64.AppImage"), b"2").unwrap();
        retire(dir, e, suffix);
        assert_eq!(names(&dir.join(OLD_DIR)), ["rpcs3-v2_linux64.AppImage"]);
        // Another emulator's, and one named otherwise, are left alone.
        assert!(names(dir).is_empty());
        assert!(dir.join("RPCS3-mine.AppImage").exists());
        assert!(dir.join("mGBA-0.10.5-appimage-x64.appimage").exists());
        assert!(is_current(&dir.join("RPCS3-mine.AppImage"), Some(5)));
        assert!(!is_current(&dir.join("RPCS3-mine.AppImage"), Some(6)));
    }
}
