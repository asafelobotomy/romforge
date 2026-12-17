//! Which verified games lack one of Redump's extras, and where it goes.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, params};

use super::{Extra, Fix, Pack};
use crate::{Error, systems};

/// One copy of one of a game's ROMs.
#[derive(Debug, Clone)]
pub(super) struct Copy {
    /// The DAT's name for the ROM.
    pub rom: String,
    pub path: PathBuf,
    pub member: String,
}

/// The verified copies of every game of `system_id` in a Redump DAT, by
/// game name.
fn redump_games(conn: &Connection, system_id: i64) -> Result<BTreeMap<String, Vec<Copy>>, Error> {
    let mut stmt = conn.prepare(concat!(
        "SELECT g.name, ",
        crate::db::rom_name!("r", "g"),
        ", f.path, f.member
         FROM games g JOIN dats d ON d.dat_id = g.dat_id
         JOIN roms r ON r.game_id = g.game_id
         JOIN matches m ON m.rom_id = r.rom_id AND m.out_of_scope = 0 AND m.via IN ",
        crate::report::strong!(),
        "
         JOIN files f ON f.file_id = m.file_id AND f.status IN ",
        crate::report::holding!(),
        "
         WHERE d.system_id = ?1
           AND (d.source_path LIKE '%redump.org%' OR d.url LIKE '%redump.org%'
                OR d.homepage LIKE '%redump%')
         ORDER BY g.name, f.path, f.member"
    ))?;
    let mut out: BTreeMap<String, Vec<Copy>> = BTreeMap::new();
    for r in stmt.query_map(params![system_id], |r| {
        Ok((
            r.get::<_, String>(0)?,
            Copy {
                rom: r.get(1)?,
                path: PathBuf::from(r.get::<_, String>(2)?),
                member: r.get(3)?,
            },
        ))
    })? {
        let (game, copy) = r?;
        out.entry(game).or_default().push(copy);
    }
    Ok(out)
}

fn ext_is(p: &Path, ext: &str) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext))
}

/// `image` with `ext` in place of its own extension.
fn beside(image: &Path, ext: &str) -> PathBuf {
    image.with_extension(ext)
}

/// The game's disc images a sidecar goes beside: each CHD, else its loose
/// cue sheet (matched, or any beside its first track that lists it), else
/// the cue sheet a Cue fix writes (`<game>.cue`). One disc per game.
pub(super) fn images(copies: &[Copy], game: &str) -> Vec<PathBuf> {
    let mut chds: Vec<PathBuf> = copies
        .iter()
        .filter(|c| ext_is(&c.path, "chd"))
        .map(|c| c.path.clone())
        .collect();
    chds.dedup();
    if !chds.is_empty() {
        return chds;
    }
    let loose: Vec<&Copy> = copies.iter().filter(|c| c.member.is_empty()).collect();
    if let Some(cue) = loose.iter().find(|c| ext_is(&c.path, "cue")) {
        return vec![cue.path.clone()];
    }
    let Some(first) = loose.first() else {
        return Vec::new();
    };
    let (Some(dir), Some(name)) = (first.path.parent(), first.path.file_name()) else {
        return Vec::new();
    };
    let name = name.to_string_lossy();
    let listing = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .find(|p| ext_is(p, "cue") && std::fs::read_to_string(p).is_ok_and(|s| s.contains(name.as_ref())));
    vec![listing.unwrap_or_else(|| dir.join(format!("{}.cue", crate::organize::sanitize(game))))]
}

/// A sheet for a game whose tracks are loose files in one folder with no
/// sheet: where it goes and the tracks' names on disk, by DAT name.
/// `None` when one of `tracks` has no loose copy, they are in different
/// folders, or a sheet of `ext` (or a cue) is beside them already.
pub(super) fn sheet_place(
    copies: &[Copy],
    tracks: &[String],
    game: &str,
    ext: &str,
) -> Option<(PathBuf, Vec<(String, String)>)> {
    let mut renames = Vec::new();
    let mut dir: Option<&Path> = None;
    for t in tracks {
        let c = copies.iter().find(|c| &c.rom == t && c.member.is_empty())?;
        let d = c.path.parent()?;
        if dir.is_some_and(|x| x != d) {
            return None;
        }
        dir = Some(d);
        renames.push((t.clone(), c.path.file_name()?.to_string_lossy().into_owned()));
    }
    let dir = dir?;
    // A sheet already there (any name) that lists one of these tracks.
    let listed = std::fs::read_dir(dir).ok()?.flatten().any(|e| {
        let p = e.path();
        (ext_is(&p, "cue") || ext_is(&p, ext))
            && std::fs::read_to_string(&p)
                .is_ok_and(|s| renames.iter().any(|(_, on_disk)| s.contains(on_disk.as_str())))
    });
    if listed {
        return None;
    }
    let path = dir.join(format!("{}.{ext}", crate::organize::sanitize(game)));
    (!path.exists()).then_some((path, renames))
}

/// What every verified Redump game lacks among the extras in the kept
/// packs (fetched beforehand with [`super::ensure_pack`]; a pack not kept
/// adds nothing). Nothing is written.
pub fn plan(conn: &Connection, cache: &Path) -> Result<Vec<Fix>, Error> {
    let mut out = Vec::new();
    for s in systems::SYSTEMS {
        for &code in s.redump {
            let kinds: Vec<Extra> = Extra::ALL.into_iter().filter(|e| e.has(code)).collect();
            if kinds.is_empty() {
                continue;
            }
            let games = redump_games(conn, s.id)?;
            if games.is_empty() {
                continue;
            }
            for extra in kinds {
                let Some(mut pack) = Pack::open(cache, extra, code) else {
                    continue;
                };
                for (game, copies) in &games {
                    if pack.get(game, extra).is_none() {
                        continue;
                    }
                    for (path, renames) in places(extra, game, copies) {
                        out.push(Fix {
                            system: s.key,
                            game: game.clone(),
                            extra,
                            code,
                            path,
                            renames,
                        });
                    }
                }
            }
        }
    }
    Ok(out)
}

/// Where `extra` would go for `game`, and a sheet's track names.
fn places(extra: Extra, game: &str, copies: &[Copy]) -> Vec<(PathBuf, Vec<(String, String)>)> {
    match extra {
        Extra::Sbi => images(copies, game)
            .into_iter()
            .map(|i| beside(&i, "sbi"))
            .filter(|p| !p.exists())
            .map(|p| (p, Vec::new()))
            .collect(),
        Extra::DiscKey => copies
            .iter()
            .filter(|c| c.member.is_empty() && ext_is(&c.path, "iso"))
            .map(|c| beside(&c.path, "dkey"))
            .filter(|p| !p.exists())
            .map(|p| (p, Vec::new()))
            .take(1)
            .collect(),
        Extra::Cue | Extra::Gdi => {
            // A CHD needs no sheet; a matched cue is one already.
            if copies
                .iter()
                .any(|c| ext_is(&c.path, "chd") || ext_is(Path::new(&c.rom), "cue"))
            {
                return Vec::new();
            }
            let mut tracks: Vec<String> = copies
                .iter()
                .map(|c| c.rom.clone())
                .filter(|r| !ext_is(Path::new(r), "cue"))
                .collect();
            tracks.sort();
            tracks.dedup();
            sheet_place(copies, &tracks, game, extra.ext())
                .into_iter()
                .collect()
        }
    }
}

/// The systems (ids) with a verified game of a Redump DAT.
pub(super) fn systems_with_games(conn: &Connection) -> Result<Vec<i64>, Error> {
    let mut stmt = conn.prepare(concat!(
        "SELECT DISTINCT d.system_id FROM dats d
         JOIN games g ON g.dat_id = d.dat_id
         JOIN roms r ON r.game_id = g.game_id
         JOIN matches m ON m.rom_id = r.rom_id AND m.out_of_scope = 0 AND m.via IN ",
        crate::report::strong!(),
        "
         WHERE d.system_id IS NOT NULL
           AND (d.source_path LIKE '%redump.org%' OR d.url LIKE '%redump.org%'
                OR d.homepage LIKE '%redump%')"
    ))?;
    let ids = stmt.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    Ok(ids)
}
