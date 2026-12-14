//! Patched discs named on their own: an unknown track or image beside a
//! paired PPF or xdelta that the patch makes from your verified track of
//! its game. The patch is applied in passing, only hashed
//! ([`patch::patched_sha1`]), so a disc is read once per try and never
//! written. Tried only where the patch says which file it makes: a PPF on
//! the files of the very size of one of the game's tracks, an xdelta on
//! the file it names as its target.

use std::path::Path;

use rusqlite::{Connection, params};

use super::disc::track_of;
use super::found::stem_lower;
use super::plan::tag_of;
use super::read::read_patch;
use crate::patch::{self, Kind};
use crate::view::{Derived, Relation};
use crate::{Error, systems};

struct Track {
    name: String,
    path: String,
    size: u64,
}

/// Name them; how many it named.
pub(super) fn name_patched_discs(conn: &Connection) -> Result<usize, Error> {
    let patches: Vec<(String, i64, String, String, String)> = conn
        .prepare(
            "SELECT path, system_id, title, relation, name FROM patch_files
             WHERE title IS NOT NULL AND kind IN ('PPF', 'xdelta')",
        )?
        .query_map([], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })?
        .collect::<Result<_, _>>()?;
    let mut named = 0;
    for (path, system_id, title, relation, name) in patches {
        if !systems::by_id(system_id).is_some_and(|s| s.is_disc_based) {
            continue;
        }
        let tracks = verified_tracks(conn, system_id, &title)?;
        if tracks.is_empty() {
            continue;
        }
        let Ok(pf) = read_patch(Path::new(&path)) else {
            continue;
        };
        let (archive, _) = super::read::split_member(Path::new(&path));
        let dir = archive.parent().map(|d| d.to_string_lossy().into_owned());
        // (source track, the unknown files it may make)
        let mut tries: Vec<(&Track, Vec<(String, u64)>)> = Vec::new();
        let unknown = unknown_beside(conn, dir.as_deref())?;
        match pf.kind {
            Kind::Xdelta => {
                let Some((target, source)) = crate::vcdiff::names(&pf.data) else {
                    continue;
                };
                let Some(t) = tracks.iter().find(|t| track_of(&t.name, &source)) else {
                    continue;
                };
                let made: Vec<(String, u64)> = unknown
                    .iter()
                    .filter(|(file, _, _)| stem_lower(file) == stem_lower(&target))
                    .map(|(_, sha1, size)| (sha1.clone(), *size))
                    .collect();
                tries.push((t, made));
            }
            _ => {
                for t in &tracks {
                    let made: Vec<(String, u64)> = unknown
                        .iter()
                        .filter(|(_, _, size)| *size == t.size)
                        .map(|(_, sha1, size)| (sha1.clone(), *size))
                        .collect();
                    tries.push((t, made));
                }
            }
        }
        let relation = Relation::parse(&relation).unwrap_or(Relation::Hack);
        let described = patch::ppf_records(&pf.data)
            .map(|x| x.description)
            .filter(|d| !d.trim().is_empty());
        let tag = described.unwrap_or_else(|| tag_of(&name));
        let derived = Derived {
            relation,
            base: title.clone(),
            tag: (!tag.is_empty()).then_some(tag),
        };
        for (track, made) in tries {
            if made.is_empty() {
                continue;
            }
            let Ok(Some(out)) = patch::patched_sha1(&pf.data, Path::new(&track.path)) else {
                continue;
            };
            if !made.contains(&out) {
                continue;
            }
            named += conn.execute(
                concat!(
                    "INSERT INTO manual_ids (sha1, size, system_id, title, created_at, base, relation, tag, proof)
                     VALUES (?1, ?2, ?3, ?4, ",
                    crate::db::now!(),
                    ", ?5, ?6, ?7, ?8) ON CONFLICT(sha1, size) DO NOTHING"
                ),
                params![
                    out.0,
                    out.1,
                    system_id,
                    derived.title(),
                    derived.base,
                    relation.as_str(),
                    derived.tag,
                    pf.name
                ],
            )?;
            break;
        }
    }
    Ok(named)
}

/// Your verified tracks of a disc game, as loose files (a track in a CHD
/// or an archive isn't patched in passing).
fn verified_tracks(conn: &Connection, system_id: i64, title: &str) -> Result<Vec<Track>, Error> {
    Ok(conn
        .prepare_cached(concat!(
            "SELECT DISTINCT ",
            crate::db::rom_name!("r", "g"),
            " AS rom, f.path, f.size FROM files f JOIN matches m ON m.file_id = f.file_id
             JOIN roms r ON r.rom_id = m.rom_id JOIN games g ON g.game_id = r.game_id
             JOIN dats d ON d.dat_id = g.dat_id
             WHERE d.system_id = ?1 AND g.name = ?2 AND m.via IN ",
            crate::report::strong!(),
            " AND m.stripped = 0 AND f.member = '' AND f.status IN ",
            crate::report::holding!(),
            " ORDER BY rom"
        ))?
        .query_map(params![system_id, title], |r| {
            Ok(Track {
                name: r.get(0)?,
                path: r.get(1)?,
                size: r.get(2)?,
            })
        })?
        .collect::<Result<_, _>>()?)
}

/// Unknown files (loose, or a member of an archive) in `dir`, not named or
/// declined before: (file name, sha1, size).
fn unknown_beside(conn: &Connection, dir: Option<&str>) -> Result<Vec<(String, String, u64)>, Error> {
    let Some(dir) = dir else {
        return Ok(Vec::new());
    };
    let rows: Vec<(String, String, String, u64)> = conn
        .prepare_cached(
            "SELECT path, member, sha1, size FROM files f
             WHERE status = 'unknown'
               AND NOT EXISTS (SELECT 1 FROM manual_ids m WHERE m.sha1 = f.sha1 AND m.size = f.size)
               AND NOT EXISTS (SELECT 1 FROM proofs_declined x WHERE x.sha1 = f.sha1 AND x.size = f.size)",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<Result<_, _>>()?;
    Ok(rows
        .into_iter()
        .filter(|(path, _, _, _)| Path::new(path).parent().is_some_and(|p| p == Path::new(dir)))
        .map(|(path, member, sha1, size)| {
            let name = if member.is_empty() { path } else { member };
            let name = name.rsplit(['/', '\\']).next().unwrap_or(&name).to_owned();
            (name, sha1, size)
        })
        .collect())
}
