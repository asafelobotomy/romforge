//! The site's pictures (game icons, achievement badges, the account's
//! picture), fetched when the page first shows one and kept in the cache
//! folder's `retroachievements/`, which the cache's pruning leaves (they
//! don't change; a changed one has a new name).

use std::path::{Path, PathBuf};

use super::api::MEDIA;
use crate::{Error, fetch};

/// The cache folder's subfolder for them.
pub const DIR: &str = "retroachievements";

/// The folders a site path may be in.
const KINDS: &[&str] = &["Images", "Badge", "UserPic"];

/// Where `path` (`/Badge/250336.png`; a bare badge name is a badge) is
/// kept under `cache`; `None` for a path that isn't one of the site's
/// pictures. A locked badge is `/Badge/<name>_lock.png`.
pub fn local(cache: &Path, path: &str) -> Option<PathBuf> {
    let path = if path.contains('/') {
        path.to_owned()
    } else {
        format!("/Badge/{path}.png")
    };
    let (kind, name) = path.strip_prefix('/')?.split_once('/')?;
    let ok_name = !name.is_empty()
        && !name.starts_with('.')
        && name.len() <= 80
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
        && [".png", ".jpg", ".jpeg", ".webp"]
            .iter()
            .any(|e| name.to_ascii_lowercase().ends_with(e));
    (KINDS.contains(&kind) && ok_name).then(|| cache.join(DIR).join(kind).join(name))
}

/// `path` on disk, fetched first if it isn't yet; `None` for one the site
/// doesn't have.
pub fn picture(cache: &Path, path: &str) -> Result<Option<PathBuf>, Error> {
    let file = local(cache, path)
        .ok_or_else(|| Error::Cheevos(format!("not a RetroAchievements picture: {path}")))?;
    if file.is_file() {
        return Ok(Some(file));
    }
    let rel = file
        .strip_prefix(cache.join(DIR))
        .unwrap_or(&file)
        .to_string_lossy()
        .into_owned();
    let Some(bytes) = fetch::get_image(&format!("{MEDIA}/{rel}"))? else {
        return Ok(None);
    };
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    crate::atomic::write(&file, &bytes)?;
    Ok(Some(file))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_sites_pictures() {
        let c = Path::new("/c");
        assert_eq!(
            local(c, "/Images/012345.png"),
            Some(PathBuf::from("/c/retroachievements/Images/012345.png"))
        );
        assert_eq!(
            local(c, "250336"),
            Some(PathBuf::from("/c/retroachievements/Badge/250336.png"))
        );
        assert_eq!(
            local(c, "/Badge/250336_lock.png"),
            Some(PathBuf::from("/c/retroachievements/Badge/250336_lock.png"))
        );
        assert!(local(c, "/UserPic/Max_Milyin.png").is_some());
        for bad in [
            "/Images/../x.png",
            "/Other/1.png",
            "/Images/.png",
            "/Images/a/b.png",
            "/Images/x.exe",
            "../x",
        ] {
            assert_eq!(local(c, bad), None, "{bad}");
        }
    }
}
