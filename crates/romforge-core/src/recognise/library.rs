//! Recognising the systems of the files a library has scanned: what a scan
//! already read of each (its game header, copier header, name, folder and
//! the folder's scope), and what was matched or named by you.

use std::path::Path;

use rusqlite::Connection;

use super::{Clues, How, Recognition, Tally};
use crate::{Error, Library, systems};

/// The scanned files' systems ([`super::system_of`] for each), with a
/// file matched to one system's DAT games (or named by you) counted as
/// that system's, and every ScummVM game.
pub(crate) fn scanned(conn: &Connection) -> Result<Recognition, Error> {
    let mut tally = Tally::default();
    let mut stmt = conn.prepare(concat!(
        "SELECT f.path, f.member, f.id_kind, f.header_kind, r.system_id,
           (SELECT group_concat(DISTINCT d.system_id) FROM matches m
              JOIN roms ro ON ro.rom_id = m.rom_id JOIN games g ON g.game_id = ro.game_id
              JOIN dats d ON d.dat_id = g.dat_id
            WHERE m.file_id = f.file_id AND m.out_of_scope = 0 AND d.system_id IS NOT NULL
              AND m.via IN ",
        crate::report::strong!(),
        "),
           (SELECT system_id FROM manual_ids x WHERE x.sha1 = f.sha1 AND x.size = f.size)
         FROM files f JOIN scan_roots r ON r.root_id = f.root_id"
    ))?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let path: String = row.get(0)?;
        let member: String = row.get(1)?;
        let id_kind: Option<String> = row.get(2)?;
        let header_kind: Option<String> = row.get(3)?;
        let scope: Option<i64> = row.get(4)?;
        let matched: Option<String> = row.get(5)?;
        let manual: Option<i64> = row.get(6)?;
        // Matched to exactly one system's games, or named by you.
        let known = matched
            .filter(|m| !m.contains(','))
            .and_then(|m| m.parse().ok())
            .or(manual)
            .and_then(systems::by_id);
        if let Some(s) = known {
            tally.add(s, How::Identified, 1);
            continue;
        }
        let file = Path::new(&path);
        let mut folders: Vec<String> = Vec::new();
        let name = if member.is_empty() {
            file.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        } else {
            folders.extend(file.file_stem().map(|s| s.to_string_lossy().into_owned()));
            member.rsplit('/').next().unwrap_or(&member).to_owned()
        };
        // The nearest three folders: deeper ones are the user's own layout
        // (`/home`, `Games`), not a system's.
        folders.extend(
            file.parent()
                .into_iter()
                .flat_map(|p| p.iter().rev().take(3))
                .map(|c| c.to_string_lossy().into_owned()),
        );
        tally.file(&Clues {
            name: &name,
            id_kind: id_kind.as_deref(),
            header_kind: header_kind.as_deref(),
            folders: folders.iter().map(String::as_str).collect(),
            scope,
        });
    }
    let mut games = conn.prepare("SELECT system_id, count(*) FROM folder_games GROUP BY system_id")?;
    for row in games.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
        let (id, n) = row?;
        if let Some(s) = systems::by_id(id) {
            tally.add(s, How::Identified, n as usize);
        }
    }
    Ok(tally.finish())
}

impl Library {
    /// The systems of the files this library has scanned.
    pub fn recognised_systems(&self) -> Result<Recognition, Error> {
        scanned(&self.conn)
    }
}
