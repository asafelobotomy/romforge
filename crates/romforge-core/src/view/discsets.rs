//! The files of one disc, or one multi-disc game, as one row: a disc
//! image's companions beside it (CloneCD's `.ccd`/`.sub`, Alcohol's
//! `.mds`, a LibCrypt `.sbi`), and a playlist (`.m3u`) with the discs it
//! lists. Unknown cue, GDI and TOC sheets with their tracks are in
//! [`super::folders::unknown_sheets`], which runs first.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use rusqlite::Connection;

use super::{FileRec, GameRow, RowStatus};
use crate::Error;

/// Where a file is (its folder, or archive and folder inside it) and its
/// name, lower-cased.
pub(super) fn place(f: &FileRec) -> (String, String) {
    let (path, name) = if f.member.is_empty() {
        ("", f.path.as_str())
    } else {
        (f.path.as_str(), f.member.as_str())
    };
    let (dir, base) = name.rsplit_once('/').unwrap_or(("", name));
    (format!("{path}#{dir}"), base.to_lowercase())
}

/// The extension of a (lower-case) name, and its stem.
fn split(base: &str) -> (&str, &str) {
    base.rsplit_once('.').unwrap_or((base, ""))
}

/// Whether a playlist's own name says so (`.m3u`); its content was read
/// as one at scan (`files.sheet_files`).
pub(super) fn is_playlist(base: &str) -> bool {
    split(base).1 == "m3u"
}

/// Moves row `from` into row `into`: its files, size and count.
fn join(rows: &mut BTreeMap<String, GameRow>, from: &str, into: &str) {
    if from == into || !rows.contains_key(into) {
        return;
    }
    let Some(r) = rows.remove(from) else { return };
    let Some(o) = rows.get_mut(into) else { return };
    // A ScummVM folder's size and count are its own (from disk).
    if !o.id.starts_with("d:") {
        o.files += r.files;
        o.size += r.size;
    }
    o.file_ids.extend(r.file_ids);
}

/// Identified rows first, so a companion or playlist joins the game.
fn rank(r: &GameRow) -> (bool, &str) {
    (r.status.unmatched(), r.id.as_str())
}

/// An unknown companion file (`crate::disc::COMPANIONS`) joins the row
/// holding the file of the same name beside it (`Game.sub` and `Game.ccd`
/// go with `Game.img`, `Game.sbi` with `Game.cue`), then an unknown
/// playlist joins the discs it lists: an identified game's first listed
/// disc (so Play starts the playlist), else it takes the unknown discs
/// into its own row.
pub(super) fn disc_sets(
    conn: &Connection,
    files: &[FileRec],
    rows: &mut BTreeMap<String, GameRow>,
) -> Result<(), Error> {
    let by_id: HashMap<i64, &FileRec> = files.iter().map(|f| (f.id, f)).collect();
    let lone_unknown = |r: &GameRow| -> Option<&FileRec> {
        (r.status == RowStatus::Unknown && r.file_ids.len() == 1)
            .then(|| by_id.get(&r.file_ids[0]).copied())
            .flatten()
    };

    // (place, stem) -> rows with a file there that isn't a companion.
    let mut holders: HashMap<(String, String), Vec<String>> = HashMap::new();
    for r in rows.values() {
        for f in r.file_ids.iter().filter_map(|i| by_id.get(i)) {
            let (at, base) = place(f);
            let (stem, ext) = split(&base);
            if !crate::disc::COMPANIONS.contains(&ext) && !is_playlist(&base) {
                holders
                    .entry((at, stem.to_owned()))
                    .or_default()
                    .push(r.id.clone());
            }
        }
    }
    let companions: Vec<(String, String)> = rows
        .values()
        .filter_map(|r| {
            let f = lone_unknown(r)?;
            let (at, base) = place(f);
            let (stem, ext) = split(&base);
            crate::disc::COMPANIONS.contains(&ext).then(|| {
                let into = holders
                    .get(&(at, stem.to_owned()))
                    .into_iter()
                    .flatten()
                    .filter(|id| **id != r.id)
                    .filter_map(|id| rows.get(id))
                    .min_by(|a, b| rank(a).cmp(&rank(b)))
                    .map(|o| o.id.clone());
                into.map(|i| (r.id.clone(), i))
            })?
        })
        .collect();
    for (from, into) in companions {
        join(rows, &from, &into);
    }

    // Unknown playlists and the discs they list.
    let listed: HashMap<i64, Vec<String>> = conn
        .prepare(
            "SELECT file_id, sheet_files FROM files WHERE status = 'unknown' AND sheet_files IS NOT NULL",
        )?
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
        .filter_map(|r| {
            let (id, json) = r.ok()?;
            Some((id, serde_json::from_str::<Vec<String>>(&json).ok()?))
        })
        .collect();
    let playlists: Vec<(String, String, Vec<String>)> = rows
        .values()
        .filter_map(|r| {
            let f = lone_unknown(r)?;
            let (at, base) = place(f);
            let names = listed.get(&f.id)?;
            is_playlist(&base).then(|| {
                let names = names.iter().map(|n| n.to_lowercase()).collect();
                (r.id.clone(), at, names)
            })
        })
        .collect();
    for (list, at, names) in playlists {
        // The rows holding each listed disc, in the playlist's order.
        let mut discs: Vec<String> = Vec::new();
        for name in &names {
            let holder = rows
                .values()
                .filter(|r| r.id != list)
                .filter(|r| {
                    r.file_ids
                        .iter()
                        .filter_map(|i| by_id.get(i))
                        .any(|f| place(f) == (at.clone(), name.clone()))
                })
                .min_by(|a, b| rank(a).cmp(&rank(b)));
            if let Some(h) = holder
                && !discs.contains(&h.id)
            {
                discs.push(h.id.clone());
            }
        }
        let Some(first) = discs.first() else { continue };
        if rows.get(first).is_some_and(|r| !r.status.unmatched()) {
            join(rows, &list, first);
            continue;
        }
        let unknown: BTreeSet<String> = discs
            .into_iter()
            .filter(|d| rows.get(d).is_some_and(|r| r.status == RowStatus::Unknown))
            .collect();
        for d in unknown {
            join(rows, &d, &list);
        }
    }
    Ok(())
}
