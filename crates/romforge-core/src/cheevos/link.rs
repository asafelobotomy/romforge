//! Which games of the library have a RetroAchievements set: by hash
//! (each console's list of the files its sets take, `API_GetGameList`
//! with `h=1`, kept a week), else by the game's Wikidata item
//! (RetroAchievements game ID, P11393). A hash is RetroAchievements' own:
//! for cartridges the ROM's MD5, without a copier header where the
//! system has one, so a file's MD5 or its headerless MD5 is compared;
//! for discs it is made from the disc's boot files, so discs are found
//! by Wikidata only.

use std::collections::HashMap;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::model::{int, items, text};
use super::{api, store};
use crate::Error;
use crate::job::Cancel;
use crate::systems::SYSTEMS;

/// How long a console's list is kept before a sync asks again.
const HASHES_DAYS: i64 = 7;

/// A set as a console's list gives it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Set {
    pub game_id: i64,
    pub title: String,
    pub icon: String,
    pub achievements: i64,
    pub points: i64,
    pub boards: i64,
    pub hashes: Vec<String>,
}

/// How a library game was found on RetroAchievements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Via {
    Hash,
    Wikidata,
}

/// A game of the library with a set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Linked {
    /// The library row (`g:<system id>:<title>`).
    pub row_id: String,
    pub title: String,
    pub system: String,
    pub set: Set,
    pub via: Via,
}

fn sets_from(v: &serde_json::Value) -> Vec<Set> {
    items(v)
        .into_iter()
        .map(|g| Set {
            game_id: int(g, "ID"),
            title: text(g, "Title"),
            icon: text(g, "ImageIcon"),
            achievements: int(g, "NumAchievements"),
            points: int(g, "Points"),
            boards: int(g, "NumLeaderboards"),
            hashes: items(&g["Hashes"])
                .into_iter()
                .filter_map(|h| h.as_str().map(str::to_ascii_lowercase))
                .collect(),
        })
        .collect()
}

/// The consoles (RetroAchievements' ids) of the systems the library has
/// games of.
pub fn library_consoles(conn: &Connection) -> Result<Vec<u32>, Error> {
    let mut stmt = conn.prepare(
        "SELECT DISTINCT d.system_id FROM matches m JOIN roms r ON r.rom_id = m.rom_id
         JOIN games g ON g.game_id = r.game_id JOIN dats d ON d.dat_id = g.dat_id
         WHERE d.system_id IS NOT NULL",
    )?;
    let ids: Vec<i64> = stmt.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    let mut out: Vec<u32> = ids
        .iter()
        .filter_map(|id| SYSTEMS.iter().find(|s| s.id == *id)?.retroachievements)
        .collect();
    out.sort_unstable();
    out.dedup();
    Ok(out)
}

/// Ask for the lists of `consoles` not asked for this week. Returns how
/// many were asked for.
pub fn refresh_hashes(
    conn: &Connection,
    key: &str,
    consoles: &[u32],
    cancel: &Cancel,
) -> Result<usize, Error> {
    let mut n = 0;
    for c in consoles {
        let at = store::get::<Vec<Set>>(conn, &store::hashes_key(*c))?.map(|(_, at)| at);
        if at.is_some_and(|at| store::now() - at < HASHES_DAYS * 86_400) {
            continue;
        }
        cancel.check()?;
        store::put(conn, &store::hashes_key(*c), &sets_from(&api::hashes(key, *c)?))?;
        n += 1;
    }
    Ok(n)
}

/// Every game of the library with a set, by the lists kept and the
/// Wikidata facts enrich keeps.
pub fn linked(conn: &Connection) -> Result<Vec<Linked>, Error> {
    // Each console's sets, by hash and by game.
    let mut by_hash: HashMap<(u32, String), Set> = HashMap::new();
    let mut by_id: HashMap<i64, Set> = HashMap::new();
    for s in SYSTEMS {
        let Some(c) = s.retroachievements else { continue };
        let Some(sets) = store::value::<Vec<Set>>(conn, &store::hashes_key(c))? else {
            continue;
        };
        for set in sets {
            for h in &set.hashes {
                by_hash.insert((c, h.clone()), set.clone());
            }
            by_id.insert(set.game_id, set);
        }
    }
    let mut out: HashMap<String, Linked> = HashMap::new();
    let mut add = |sid: i64, title: String, set: Set, via: Via| {
        let Some(sys) = SYSTEMS.iter().find(|s| s.id == sid) else {
            return;
        };
        let row_id = crate::view::game_id(Some(sid), &title);
        out.entry(row_id.clone()).or_insert(Linked {
            row_id,
            title,
            system: sys.key.to_owned(),
            set,
            via,
        });
    };
    let mut stmt = conn.prepare(
        "SELECT DISTINCT d.system_id, g.name, lower(f.md5), lower(coalesce(f.stripped_md5, ''))
         FROM matches m JOIN files f ON f.file_id = m.file_id
         JOIN roms r ON r.rom_id = m.rom_id JOIN games g ON g.game_id = r.game_id
         JOIN dats d ON d.dat_id = g.dat_id
         WHERE d.system_id IS NOT NULL AND m.out_of_scope = 0",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
        ))
    })?;
    for row in rows {
        let (sid, title, md5, stripped) = row?;
        let Some(c) = SYSTEMS
            .iter()
            .find(|s| s.id == sid)
            .and_then(|s| s.retroachievements)
        else {
            continue;
        };
        let set = by_hash.get(&(c, md5)).or_else(|| by_hash.get(&(c, stripped)));
        if let Some(set) = set {
            add(sid, title, set.clone(), Via::Hash);
        }
    }
    let mut stmt =
        conn.prepare("SELECT system_id, title, value FROM game_meta WHERE field = 'retroachievements_id'")?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
        ))
    })?;
    for row in rows {
        let (sid, title, id) = row?;
        let Ok(id) = id.trim().parse::<i64>() else {
            continue;
        };
        let set = by_id.get(&id).cloned().unwrap_or(Set {
            game_id: id,
            ..Set::default()
        });
        add(sid, title, set, Via::Wikidata);
    }
    let mut out: Vec<Linked> = out.into_values().collect();
    out.sort_by(|a, b| (&a.system, &a.title).cmp(&(&b.system, &b.title)));
    Ok(out)
}

#[cfg(test)]
mod tests;
