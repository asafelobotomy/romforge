//! Stage 2, step 6: what the user keeps per game, by system key and title
//! (as play time is): a favourite, and the emulator picked for it. Kept in
//! `user_games`, apart from what Enrich gathers, so nothing romforge
//! fetches ever overwrites it.

use rusqlite::{Connection, OptionalExtension, params};

use crate::Error;
use crate::launch::{Env, Played, play_summary};

const FAVOURITE: &str = "favourite";
const EMULATOR: &str = "emulator";
const HIDDEN: &str = "hidden";
const STATUS: &str = "status";
/// A game with a Steam entry of its own (`steam::games`).
const STEAM: &str = "steam";
/// How far along a game is, as its player marks it.
pub const STATUSES: [&str; 3] = ["playing", "finished", "dropped"];
/// A hidden platform is kept as a row of its own, with no title.
const WHOLE_PLATFORM: &str = "";

fn get(conn: &Connection, system: &str, title: &str, key: &str) -> Result<Option<String>, Error> {
    Ok(conn
        .query_row(
            "SELECT value FROM user_games WHERE system = ?1 AND title = ?2 AND key = ?3",
            params![system, title, key],
            |r| r.get(0),
        )
        .optional()?)
}

pub(crate) fn set(
    conn: &Connection,
    system: &str,
    title: &str,
    key: &str,
    value: Option<&str>,
) -> Result<(), Error> {
    match value {
        Some(v) => conn.execute(
            "INSERT INTO user_games (system, title, key, value) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (system, title, key) DO UPDATE SET value = excluded.value",
            params![system, title, key, v],
        )?,
        None => conn.execute(
            "DELETE FROM user_games WHERE system = ?1 AND title = ?2 AND key = ?3",
            params![system, title, key],
        )?,
    };
    Ok(())
}

pub fn set_favourite(conn: &Connection, system: &str, title: &str, on: bool) -> Result<(), Error> {
    set(conn, system, title, FAVOURITE, on.then_some("1"))
}

/// Mark a game to have a Steam entry of its own, or not.
pub fn set_in_steam(conn: &Connection, system: &str, title: &str, on: bool) -> Result<(), Error> {
    set(conn, system, title, STEAM, on.then_some("1"))
}

/// Hide a game from the lists (the window's and the fullscreen mode's),
/// or show it again. Its files, saves and details stay as they are.
pub fn set_hidden(conn: &Connection, system: &str, title: &str, on: bool) -> Result<(), Error> {
    if title.is_empty() {
        return Err(Error::Launch("a game to hide needs its title".into()));
    }
    set(conn, system, title, HIDDEN, on.then_some("1"))
}

/// Hide a whole platform from the lists, or show it again.
pub fn set_platform_hidden(conn: &Connection, system: &str, on: bool) -> Result<(), Error> {
    let s = crate::systems::by_key(system).ok_or_else(|| Error::UnknownSystem(system.to_owned()))?;
    // Kept under the key as the games carry it (`nes` is NES); a row an
    // earlier romforge kept as it was typed goes.
    if system != s.key {
        set(conn, system, WHOLE_PLATFORM, HIDDEN, None)?;
    }
    set(conn, s.key, WHOLE_PLATFORM, HIDDEN, on.then_some("1"))
}

/// Mark a game as one of [`STATUSES`], or with none take the mark away.
pub fn set_status(conn: &Connection, system: &str, title: &str, status: Option<&str>) -> Result<(), Error> {
    if let Some(s) = status
        && !STATUSES.contains(&s)
    {
        return Err(Error::Launch(format!(
            "{s:?} isn't a status: {}",
            STATUSES.join(", ")
        )));
    }
    set(conn, system, title, STATUS, status)
}

/// The emulator picked for a game (its name as `launch` takes it:
/// `retroarch:<core>`, a known emulator's or one the user added).
pub fn emulator(conn: &Connection, system: &str, title: &str) -> Result<Option<String>, Error> {
    get(conn, system, title, EMULATOR)
}

/// Pick `name` for a game (one of [`emulator_choices`]), or none to let
/// romforge choose again.
pub fn set_emulator(
    conn: &Connection,
    env: &Env,
    system: &str,
    title: &str,
    name: Option<&str>,
) -> Result<(), Error> {
    if let Some(n) = name
        && !emulator_choices(conn, env, system)?.iter().any(|c| c == n)
    {
        return Err(Error::Launch(format!(
            "{n} isn't an installed emulator for {system}"
        )));
    }
    set(conn, system, title, EMULATOR, name)
}

/// The installed emulators that play `system`, in the order romforge
/// tries them.
pub fn emulator_choices(conn: &Connection, env: &Env, system: &str) -> Result<Vec<String>, Error> {
    let s = crate::systems::by_key(system).ok_or_else(|| Error::UnknownSystem(system.to_owned()))?;
    crate::launch::installed_for(conn, env, s)
}

/// The favourites, every game's play time, and what is hidden.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Marks {
    pub favourites: Vec<(String, String)>,
    pub played: Vec<Played>,
    /// Hidden games, by system key and title.
    pub hidden: Vec<(String, String)>,
    /// Hidden platforms, by system key.
    pub hidden_platforms: Vec<String>,
    /// The games marked playing, finished or dropped: system key, title
    /// and which.
    pub status: Vec<(String, String, String)>,
    pub collections: Vec<collections::Collection>,
    /// The games chosen to have a Steam entry of their own.
    #[serde(default)]
    pub steam: Vec<(String, String)>,
}

pub fn marks(conn: &Connection) -> Result<Marks, Error> {
    let mut stmt =
        conn.prepare_cached("SELECT system, title FROM user_games WHERE key = ?1 ORDER BY system, title")?;
    let mut list = |key: &str| -> Result<Vec<(String, String)>, Error> {
        Ok(stmt
            .query_map([key], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?)
    };
    let favourites = list(FAVOURITE)?;
    let (platforms, hidden): (Vec<_>, Vec<_>) = list(HIDDEN)?
        .into_iter()
        .partition(|(_, title)| title == WHOLE_PLATFORM);
    let status = conn
        .prepare_cached("SELECT system, title, value FROM user_games WHERE key = ?1 ORDER BY system, title")?
        .query_map([STATUS], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let steam = list(STEAM)?;
    Ok(Marks {
        steam,
        collections: collections::all(conn)?,
        status,
        favourites,
        played: play_summary(conn)?,
        hidden,
        hidden_platforms: platforms.into_iter().map(|(system, _)| system).collect(),
    })
}

pub mod collections;
pub mod versions;

#[cfg(test)]
mod tests;
