//! Reading a BIOS drop for an import plan: every file's hashes, kept for
//! the last drop so the import that follows its plan doesn't read every
//! file twice more.

use std::path::PathBuf;

use super::places::is_zip;
use super::walk::{Progress, SourceId, walk};

/// Every file in `paths` and its hashes, and the parts that couldn't be
/// read.
type Read = (Vec<(SourceId, crate::hash::Digest)>, Vec<(String, String)>);

/// The last drop read: its paths and every file's size and modification
/// time under them, and what [`read`] found. Importing a drop right after
/// planning it (the app's Import, `firmware import`) then reads each file
/// once to copy it rather than twice; a file changed since is read again.
static LAST_READ: std::sync::Mutex<Option<(ReadKey, Read)>> = std::sync::Mutex::new(None);

type ReadKey = (Vec<PathBuf>, Vec<(PathBuf, Option<crate::scan::Stamp>)>);

fn read_key(paths: &[PathBuf]) -> ReadKey {
    let files = crate::av::files_under(paths)
        .into_iter()
        .map(|f| {
            let s = crate::scan::Stamp::of(&f);
            (f, s)
        })
        .collect();
    (paths.to_vec(), files)
}

/// Hash every file in `paths` (`progress` as each is read), or what the
/// last read of the same, unchanged drop found.
pub(super) fn read(paths: &[PathBuf], progress: &mut Progress) -> Read {
    let key = read_key(paths);
    let last = LAST_READ.lock().map(|g| g.clone()).unwrap_or_default();
    if let Some((k, found)) = last
        && k == key
    {
        return found;
    }
    let (mut found, mut skipped) = (Vec::new(), Vec::new());
    walk(
        paths,
        &|name| is_zip(name),
        &mut |id, r, size| {
            let d = crate::hash::hash_stream(r, size)?.raw;
            found.push((id.clone(), d));
            Ok(())
        },
        &mut skipped,
        progress,
    );
    // A stopped read is not kept: the next one reads it all.
    if !crate::job::stop_asked()
        && let Ok(mut g) = LAST_READ.lock()
    {
        *g = Some((key, (found.clone(), skipped.clone())));
    }
    (found, skipped)
}
