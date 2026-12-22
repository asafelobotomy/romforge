//! `cheevos_cache`: what the Web API answered, as romforge's own JSON
//! ([`super::model`]), by what it is:
//! - `profile`, `games`, `unlocks`, `awards`: the account (a sync);
//! - `game:<id>`, `boards:<id>`: a game's set, and the account's entries
//!   on its leaderboards;
//! - `hashes:<console>`: a console's games with achievements and the
//!   hashes they take, for finding them in the library;
//! - `guides`: which games the guides wiki has a guide for;
//! - `synced`: when the last sync ended.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::Error;

pub const PROFILE: &str = "profile";
pub const GAMES: &str = "games";
pub const UNLOCKS: &str = "unlocks";
pub const AWARDS: &str = "awards";
pub const GUIDES: &str = "guides";
pub const SYNCED: &str = "synced";

pub fn game_key(id: i64) -> String {
    format!("game:{id}")
}

pub fn boards_key(id: i64) -> String {
    format!("boards:{id}")
}

pub fn hashes_key(console: u32) -> String {
    format!("hashes:{console}")
}

/// Seconds since 1970.
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

pub fn put<T: Serialize>(conn: &Connection, what: &str, v: &T) -> Result<(), Error> {
    let body = serde_json::to_string(v).map_err(|e| Error::Cheevos(e.to_string()))?;
    conn.execute(
        "INSERT INTO cheevos_cache (what, body, fetched_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(what) DO UPDATE SET body = excluded.body, fetched_at = excluded.fetched_at",
        params![what, body, now()],
    )?;
    Ok(())
}

/// What is kept under `what` and when it was fetched; `None` when
/// nothing is, or it no longer reads (an older shape).
pub fn get<T: DeserializeOwned>(conn: &Connection, what: &str) -> Result<Option<(T, i64)>, Error> {
    let row: Option<(String, i64)> = conn
        .query_row(
            "SELECT body, fetched_at FROM cheevos_cache WHERE what = ?1",
            [what],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    Ok(row.and_then(|(b, at)| serde_json::from_str(&b).ok().map(|v| (v, at))))
}

/// [`get`] without the time.
pub fn value<T: DeserializeOwned>(conn: &Connection, what: &str) -> Result<Option<T>, Error> {
    Ok(get(conn, what)?.map(|(v, _)| v))
}

/// Every kept game set, by game.
pub fn games_kept(conn: &Connection) -> Result<Vec<(String, i64)>, Error> {
    let mut stmt = conn.prepare("SELECT body, fetched_at FROM cheevos_cache WHERE what LIKE 'game:%'")?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Forget everything (signing out, another account).
pub fn clear(conn: &Connection) -> Result<(), Error> {
    conn.execute("DELETE FROM cheevos_cache", [])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_and_forgets() {
        let lib = crate::Library::open_in_memory().unwrap();
        let c = &lib.conn;
        assert_eq!(value::<Vec<i64>>(c, GAMES).unwrap(), None);
        put(c, GAMES, &vec![1, 2]).unwrap();
        put(c, GAMES, &vec![3]).unwrap();
        put(c, &game_key(3), &"x").unwrap();
        assert_eq!(value::<Vec<i64>>(c, GAMES).unwrap(), Some(vec![3]));
        assert_eq!(value::<String>(c, GAMES).unwrap(), None, "another shape: nothing");
        assert_eq!(games_kept(c).unwrap().len(), 1);
        clear(c).unwrap();
        assert_eq!(value::<Vec<i64>>(c, GAMES).unwrap(), None);
    }
}
