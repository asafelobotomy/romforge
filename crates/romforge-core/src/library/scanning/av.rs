//! The antivirus at scan time: every file of the scan the antivirus has
//! not found clean before (new, or changed since) is looked at once the
//! folder has been read; a flagged one is kept out of the library while
//! Settings' `scan_imports` is `block`. What it has looked at is kept as
//! it goes, and Stop stops it ([`record::check`]).

use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;

use rusqlite::Connection;

use crate::av::record::{self, AvCheck};
use crate::job::Cancel;
use crate::{Error, ScanProgress};

/// Look at the files `seen` (and the patches beside them); the held ones
/// leave `seen` and `patches`, so the scan drops their rows. `read`: the
/// scan's totals so far, which its progress keeps showing.
pub(super) fn check(
    conn: &Connection,
    seen: &mut HashSet<String>,
    patches: &mut BTreeSet<PathBuf>,
    cancel: &Cancel,
    read: ScanProgress,
    mut progress: impl FnMut(ScanProgress),
) -> Result<Option<AvCheck>, Error> {
    let mode = crate::settings::load(conn)?.scan_imports;
    let mut files: Vec<PathBuf> = seen.iter().map(PathBuf::from).collect();
    files.extend(patches.iter().cloned());
    files.sort();
    files.dedup();
    let check = record::check(conn, &files, &mode, cancel, |done, all| {
        progress(ScanProgress {
            av_done: done,
            av_total: all,
            ..read
        })
    })?;
    if let Some(c) = &check {
        for held in c.held() {
            if let Some(p) = held.to_str() {
                seen.remove(p);
            }
            patches.remove(&held);
        }
    }
    Ok(check)
}
