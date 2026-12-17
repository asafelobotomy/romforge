//! Writing Redump's extras beside the games, journaled as a cleanup batch
//! so Undo takes them away again.

use std::collections::HashMap;
use std::io::Write as _;
use std::path::Path;

use rusqlite::Connection;

use super::{Applied, Extra, Fix, Pack};
use crate::Error;

/// A sheet with each quoted track name in `renames` (the DAT's name, then
/// the file's on disk) put in its place. `None` when it names a file not
/// in `renames`: the game's tracks aren't all there.
pub(super) fn renamed(sheet: &str, renames: &[(String, String)]) -> Option<String> {
    let map: HashMap<&str, &str> = renames.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    let mut out = String::with_capacity(sheet.len());
    let mut named = 0;
    for line in sheet.split_inclusive('\n') {
        let Some(open) = line.find('"') else {
            out.push_str(line);
            continue;
        };
        let close = open + 1 + line[open + 1..].find('"')?;
        let to = map.get(&line[open + 1..close])?;
        out.push_str(&line[..=open]);
        out.push_str(to);
        out.push_str(&line[close..]);
        named += 1;
    }
    (named > 0).then_some(out)
}

/// Write each fix (never over a file), as one cleanup batch: Undo in
/// Rename & Cleanup's history removes them. Fixes whose pack or entry
/// is gone, or whose sheet names a track that isn't there, are skipped.
pub fn apply(conn: &Connection, cache: &Path, fixes: &[Fix]) -> Result<Applied, Error> {
    let mut out = Applied::default();
    if fixes.is_empty() {
        return Ok(out);
    }
    conn.execute(
        concat!(
            "INSERT INTO cleanup_batches (created_at, keep_originals) VALUES (",
            crate::db::now!(),
            ", 1)"
        ),
        [],
    )?;
    let batch = conn.last_insert_rowid();
    let mut packs: HashMap<(Extra, &str), Option<Pack>> = HashMap::new();
    for fix in fixes {
        let pack = packs
            .entry((fix.extra, fix.code))
            .or_insert_with(|| Pack::open(cache, fix.extra, fix.code));
        let Some(bytes) = pack.as_mut().and_then(|p| p.get(&fix.game, fix.extra)) else {
            out.skipped
                .push((fix.game.clone(), "not in Redump's pack".into()));
            continue;
        };
        let bytes = match fix.extra {
            Extra::Cue | Extra::Gdi => {
                let text = String::from_utf8_lossy(&bytes);
                match renamed(&text, &fix.renames) {
                    Some(t) => t.into_bytes(),
                    None => {
                        out.skipped
                            .push((fix.game.clone(), "not every track is there".into()));
                        continue;
                    }
                }
            }
            Extra::Sbi | Extra::DiscKey => bytes,
        };
        match write_new(&fix.path, &bytes) {
            Ok(()) => {
                crate::cleanup::journal_output(conn, batch, &fix.path, "file")?;
                out.written.push(fix.path.clone());
            }
            Err(e) => out.skipped.push((fix.game.clone(), e.to_string())),
        }
    }
    if out.written.is_empty() {
        conn.execute("DELETE FROM cleanup_batches WHERE batch_id = ?1", [batch])?;
    }
    Ok(out)
}

/// Create `path` with `bytes`; an existing file is an error, never replaced.
fn write_new(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    f.write_all(bytes)?;
    f.sync_all()
}
