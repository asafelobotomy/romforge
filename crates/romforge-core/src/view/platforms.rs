//! Finishing a view: sorting, grouping, and counting games per platform.

use std::collections::BTreeMap;

use rusqlite::Connection;

use super::pictures::{pictures, release_years};
use super::sort::sort_key;
use super::stores::store_rows;
use super::versions::group_versions;
use super::{GameRow, LibraryView, Platform};
use crate::{Error, systems};

/// Sort, group versions, count games per platform.
pub(super) fn finish(conn: &Connection, mut rows: Vec<GameRow>, listing: bool) -> Result<LibraryView, Error> {
    for r in &mut rows {
        r.name = crate::names::parse(r.label.as_deref().unwrap_or(&r.title));
    }
    let shown = |r: &GameRow| sort_key(&r.name.title);
    rows.sort_by(|a, b| shown(a).cmp(&shown(b)).then_with(|| a.system.cmp(&b.system)));
    group_versions(conn, &mut rows, listing)?;
    // Missing rows added while grouping still need a parsed name.
    for r in &mut rows {
        if r.name.title.is_empty() {
            r.name = crate::names::parse(r.label.as_deref().unwrap_or(&r.title));
        }
    }
    playable_groups(&mut rows);
    release_years(conn, &mut rows)?;
    pictures(conn, &mut rows)?;
    store_rows(conn, &mut rows)?;
    if listing {
        // Originals added for missing games go in their place.
        rows.sort_by(|a, b| shown(a).cmp(&shown(b)).then_with(|| a.system.cmp(&b.system)));
    }
    // Games, not versions; whatever isn't matched yet counts under
    // Unidentified whatever its platform.
    for r in &mut rows {
        r.unmatched = r.status.unmatched() || r.system_id.is_none();
    }
    let mut counts: BTreeMap<Option<i64>, usize> = BTreeMap::new();
    for r in rows.iter().filter(|r| r.main) {
        *counts
            .entry(if r.unmatched { None } else { r.system_id })
            .or_default() += 1;
    }
    let mut platforms: Vec<Platform> = counts
        .into_iter()
        .map(|(id, games)| {
            let sys = id.and_then(systems::by_id);
            Platform {
                system: sys.map(|s| s.key.to_owned()),
                short: sys.map_or("?".to_owned(), |s| short_name(s.key)),
                name: sys.map_or("Unidentified".to_owned(), |s| s.name.to_owned()),
                manufacturer: sys.map(|s| s.manufacturer.to_owned()),
                games,
            }
        })
        .collect();
    platforms.sort_by(|a, b| (a.system.is_none(), &a.name).cmp(&(b.system.is_none(), &b.name)));
    Ok(LibraryView { platforms, rows })
}

/// An icon label from a system key: short keys as they are ("SNES",
/// "Lynx"), longer ones as their capitals and digits ("Game Boy Advance" ->
/// "GBA", "PlayStation 2" -> "PS2", "Commodore 64" -> "C64").
pub fn short_name(key: &str) -> String {
    if key.chars().count() <= 5 {
        return key.to_owned();
    }
    let s: String = key
        .chars()
        .filter(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        .collect();
    if s.chars().count() >= 2 {
        s.chars().take(5).collect()
    } else {
        key.chars()
            .filter(|c| c.is_alphanumeric())
            .take(3)
            .collect::<String>()
            .to_uppercase()
    }
}

/// Each row's `can_play`: it is playable, or it is the main row of a
/// group with a playable version (its own file may be Missing or
/// Incomplete while another region plays). A ScummVM game still in its
/// archive (`packed`) isn't: Play offers to unpack it first.
fn playable_groups(rows: &mut [GameRow]) {
    let groups: std::collections::HashSet<String> = rows
        .iter()
        .filter(|r| r.playable)
        .filter_map(|r| r.group.clone())
        .collect();
    for r in rows {
        r.can_play = r.playable || (r.main && r.group.as_ref().is_some_and(|g| groups.contains(g)));
    }
}

#[cfg(test)]
mod tests {
    use super::super::patches::bare_row;
    use super::*;
    use crate::view::RowStatus;

    #[test]
    fn a_main_row_plays_when_a_version_does() {
        let row = |id: &str, main: bool, playable: bool, group: Option<&str>| {
            let mut r = bare_row(id.into(), Some(1), id, RowStatus::Verified);
            (r.main, r.playable, r.group) = (main, playable, group.map(str::to_owned));
            r
        };
        let mut rows = vec![
            row("eu", true, false, Some("g")),
            row("us", false, true, Some("g")),
            row("jp", false, false, Some("g")),
            row("lone", true, false, None),
            row("ok", true, true, None),
            row("gone", true, false, Some("h")),
        ];
        playable_groups(&mut rows);
        let can: Vec<bool> = rows.iter().map(|r| r.can_play).collect();
        assert_eq!(can, [true, true, false, false, true, false]);
    }
}
