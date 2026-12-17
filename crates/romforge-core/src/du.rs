//! How much a folder holds and how much room its drive has left: one
//! reading for the trash, moving an emulator's data in, and the Dashboard.

use std::path::Path;

/// Files under `p` (or `p` itself, a file) and their bytes. Links are not
/// followed; what can't be read counts as nothing.
pub(crate) fn files_under(p: &Path) -> (usize, u64) {
    walkdir::WalkDir::new(p)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
        .fold((0, 0), |(n, b), e| {
            (n + 1, b + e.metadata().map_or(0, |m| m.len()))
        })
}

/// Free bytes on the drive holding `p` (or its nearest folder that exists).
pub(crate) fn free_at(p: &Path) -> Option<u64> {
    let at = p.ancestors().find(|a| a.exists())?;
    let s = rustix::fs::statvfs(at).ok()?;
    Some(s.f_bavail.saturating_mul(s.f_frsize))
}

/// The size of the drive holding `p`, in bytes.
pub(crate) fn drive_size(p: &Path) -> Option<u64> {
    let at = p.ancestors().find(|a| a.exists())?;
    let s = rustix::fs::statvfs(at).ok()?;
    Some(s.f_blocks.saturating_mul(s.f_frsize))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_files_and_bytes() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir(d.path().join("a")).unwrap();
        std::fs::write(d.path().join("a/x"), b"12345").unwrap();
        std::fs::write(d.path().join("y"), b"123").unwrap();
        assert_eq!(files_under(d.path()), (2, 8));
        assert_eq!(files_under(&d.path().join("y")), (1, 3));
        assert_eq!(files_under(&d.path().join("gone")), (0, 0));
        assert!(free_at(&d.path().join("not/yet")).is_some());
        assert!(drive_size(d.path()).unwrap() >= free_at(d.path()).unwrap());
    }
}
