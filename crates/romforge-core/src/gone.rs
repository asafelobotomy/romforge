//! Whether a stored path still exists, and if not, whether the file is gone
//! (deleted, moved, renamed) or only out of reach (its drive isn't
//! connected). Only a file that is gone is forgotten
//! ([`crate::Library::forget_gone`]).

use std::collections::HashMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// Where a stored path stands on disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Place {
    Here,
    /// Nothing there, on a drive that is.
    Gone,
    /// Nothing there, but its drive or folder may not be connected (or
    /// can't be read): it may come back.
    Away,
}

/// Looks paths up, remembering each folder's answer (a library's files
/// share few folders).
#[derive(Debug, Default)]
pub(crate) struct Looker {
    /// Drives `/etc/fstab` names that aren't mounted now.
    unmounted: Vec<PathBuf>,
    sandboxed: bool,
    /// What a missing path in this folder is.
    missing_in: HashMap<PathBuf, Place>,
}

impl Looker {
    pub fn new() -> Self {
        let read = |p: &Path| std::fs::read_to_string(p).unwrap_or_default();
        // No mount table to read: nothing says a drive is missing.
        let mounted = read(Path::new("/proc/self/mountinfo"));
        let fstab = read(&crate::host::seen(Path::new("/etc/fstab")));
        Looker {
            unmounted: if mounted.is_empty() {
                Vec::new()
            } else {
                unmounted(&fstab, &mounted)
            },
            sandboxed: crate::host::sandboxed(),
            missing_in: HashMap::new(),
        }
    }

    /// `within`: the folder `path` was scanned from (or its own, for a file
    /// romforge wrote). Inside a Flatpak that folder must be there for the
    /// file to be gone: one the sandbox can't see looks missing too.
    pub fn look(&mut self, path: &Path, within: &Path) -> Place {
        match std::fs::metadata(path) {
            Ok(_) => return Place::Here,
            Err(e) if !missing(&e) => return Place::Away,
            Err(_) => {}
        }
        // A link that leads nowhere: its target may be on another drive.
        if std::fs::symlink_metadata(path).is_ok() || (self.sandboxed && !within.is_dir()) {
            return Place::Away;
        }
        let Some(dir) = path.parent() else {
            return Place::Away;
        };
        if let Some(known) = self.missing_in.get(dir) {
            return *known;
        }
        let place = if self.unmounted.iter().any(|m| path.starts_with(m)) {
            Place::Away
        } else {
            nearest(dir)
        };
        self.missing_in.insert(dir.to_owned(), place);
        place
    }
}

fn missing(e: &std::io::Error) -> bool {
    matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
}

/// What a missing path in `dir` is, by the nearest folder above it that is
/// there.
fn nearest(dir: &Path) -> Place {
    for up in dir.ancestors() {
        match std::fs::symlink_metadata(up) {
            Ok(_) => {
                return match std::fs::metadata(up) {
                    Ok(_) if holds_drives(up) || empty_mount_point(up) => Place::Away,
                    Ok(_) => Place::Gone,
                    Err(_) => Place::Away,
                };
            }
            Err(e) if missing(&e) => {}
            Err(_) => return Place::Away,
        }
    }
    Place::Away
}

/// A folder drives are mounted in: one missing from it may be unplugged.
fn holds_drives(dir: &Path) -> bool {
    dir.starts_with("/run")
        || ["/", "/mnt", "/media", "/home"].iter().any(|d| dir == Path::new(d))
        // `/media/<user>/`
        || dir.parent() == Some(Path::new("/media"))
}

/// An empty folder where drives are mounted (`/mnt/games` with nothing on it).
fn empty_mount_point(dir: &Path) -> bool {
    dir.parent().is_some_and(holds_drives)
        && std::fs::read_dir(dir).map_or(true, |mut entries| entries.next().is_none())
}

/// The mount points `fstab` names that `mountinfo` doesn't have.
fn unmounted(fstab: &str, mountinfo: &str) -> Vec<PathBuf> {
    let mounted: Vec<PathBuf> = mountinfo
        .lines()
        .filter_map(|l| l.split_whitespace().nth(4))
        .map(unescape)
        .collect();
    fstab
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| l.split_whitespace().nth(1))
        .filter(|m| m.starts_with('/') && *m != "/")
        .map(unescape)
        .filter(|m| !mounted.contains(m))
        .collect()
}

/// Both tables write a space as `\040` (and a tab, a newline and a
/// backslash alike).
fn unescape(s: &str) -> PathBuf {
    PathBuf::from(
        s.replace("\\040", " ")
            .replace("\\011", "\t")
            .replace("\\012", "\n")
            .replace("\\134", "\\"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_deleted_file_is_gone_and_an_unplugged_drives_is_not() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("roms");
        std::fs::create_dir_all(root.join("SNES")).unwrap();
        std::fs::write(root.join("SNES/a.sfc"), "a").unwrap();
        let mut l = Looker::default();
        assert_eq!(l.look(&root.join("SNES/a.sfc"), &root), Place::Here);
        assert_eq!(l.look(&root.join("SNES/b.sfc"), &root), Place::Gone);
        assert_eq!(l.look(&root.join("NES/deeper/c.nes"), &root), Place::Gone);
        // The scanned folder itself was deleted or renamed.
        let old = tmp.path().join("old");
        assert_eq!(l.look(&old.join("d.nes"), &old), Place::Gone);

        for away in [
            "/run/media/me/no-such-card/a.sfc",
            "/media/no-such-user/card/a.sfc",
            "/mnt/no-such-drive/a.sfc",
            "/no-such-folder/a.sfc",
        ] {
            assert_eq!(l.look(Path::new(away), Path::new("/")), Place::Away, "{away}");
        }
        let mut l = Looker {
            unmounted: vec![root.join("card")],
            ..Looker::default()
        };
        assert_eq!(l.look(&root.join("card/a.sfc"), &root), Place::Away);
        assert_eq!(l.look(&root.join("cards/a.sfc"), &root), Place::Gone);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_that_leads_nowhere_may_come_back() {
        let tmp = tempfile::tempdir().unwrap();
        let link = tmp.path().join("roms");
        std::os::unix::fs::symlink("/mnt/no-such-drive", &link).unwrap();
        let mut l = Looker::default();
        assert_eq!(l.look(&link, tmp.path()), Place::Away);
        assert_eq!(l.look(&link.join("a.sfc"), &link), Place::Away);
    }

    #[test]
    fn in_a_flatpak_the_scanned_folder_must_be_seen() {
        let tmp = tempfile::tempdir().unwrap();
        let mut l = Looker {
            sandboxed: true,
            ..Looker::default()
        };
        let unseen = tmp.path().join("unseen");
        assert_eq!(l.look(&unseen.join("a.sfc"), &unseen), Place::Away);
        assert_eq!(l.look(&tmp.path().join("a.sfc"), tmp.path()), Place::Gone);
    }

    #[test]
    fn fstabs_drives_that_are_not_mounted() {
        let fstab = "# <file system> <mount point>\nUUID=1 / ext4 defaults 0 1\n\
                     UUID=2 /srv/games ext4 nofail 0 2\nUUID=3 /srv/My\\040Card vfat noauto 0 0\n\
                     UUID=4 none swap sw 0 0\n";
        let mountinfo =
            "22 1 8:1 / / rw - ext4 /dev/sda1 rw\n30 22 8:2 / /srv/games rw - ext4 /dev/sdb1 rw\n";
        assert_eq!(unmounted(fstab, mountinfo), [PathBuf::from("/srv/My Card")]);
    }
}
