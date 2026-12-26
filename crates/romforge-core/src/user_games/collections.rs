//! Collections: lists of games the user makes ("Couch co-op", "To
//! finish"), and searches saved as one (every game whose title the saved
//! filter finds). Kept in `user_games`: a collection is a row with no
//! system, its name as the title and, for a saved search, the filter as
//! the value; a game in one is a row under the key `in:<name>`.

use rusqlite::{Connection, params};

use super::set;
use crate::Error;

const COLLECTION: &str = "collection";
const IN: &str = "in:";
/// A collection's row has no system.
const NO_SYSTEM: &str = "";

/// A collection: its games (by system key and title), or the filter it
/// was saved from.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Collection {
    pub name: String,
    /// A saved search's filter; its games are whatever it finds.
    pub search: Option<String>,
    pub games: Vec<(String, String)>,
}

fn named(name: &str) -> Result<&str, Error> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 60 || name.chars().any(char::is_control) {
        return Err(Error::Launch(
            "a collection needs a name of 1 to 60 characters".into(),
        ));
    }
    Ok(name)
}

fn exists(conn: &Connection, name: &str) -> Result<bool, Error> {
    Ok(conn
        .prepare_cached("SELECT 1 FROM user_games WHERE system = ?1 AND title = ?2 AND key = ?3")?
        .exists(params![NO_SYSTEM, name, COLLECTION])?)
}

/// Make collection `name`, or with `search` save that filter as one (an
/// existing one's filter is replaced; a list of games stays one).
pub fn create(conn: &Connection, name: &str, search: Option<&str>) -> Result<(), Error> {
    let name = named(name)?;
    let search = search.map(str::trim).filter(|s| !s.is_empty());
    if search.is_none() && exists(conn, name)? {
        return Ok(());
    }
    // A search saved under the name of a collection made by hand would
    // put its games out of sight: said, not done.
    if search.is_some() {
        let picked: i64 = conn.query_row(
            "SELECT count(*) FROM user_games WHERE key = ?1",
            [format!("{IN}{name}")],
            |r| r.get(0),
        )?;
        if picked > 0 {
            return Err(Error::Launch(format!(
                "{name} is a collection of {picked} game(s) you picked: save the search under another name, or delete {name} first"
            )));
        }
    }
    set(conn, NO_SYSTEM, name, COLLECTION, Some(search.unwrap_or("")))
}

/// Take collection `name` away, with what it held (the games stay).
pub fn delete(conn: &Connection, name: &str) -> Result<(), Error> {
    conn.execute(
        "DELETE FROM user_games WHERE key = ?1",
        [format!("{IN}{}", name.trim())],
    )?;
    set(conn, NO_SYSTEM, name.trim(), COLLECTION, None)
}

/// Put a game in collection `name` (made if it isn't there), or take it out.
pub fn put(conn: &Connection, name: &str, system: &str, title: &str, on: bool) -> Result<(), Error> {
    let name = named(name)?;
    if system.is_empty() || title.is_empty() {
        return Err(Error::Launch(
            "a game in a collection needs its platform and title".into(),
        ));
    }
    if on {
        create(conn, name, None)?;
    }
    set(conn, system, title, &format!("{IN}{name}"), on.then_some("1"))
}

/// Every collection, by name.
pub fn all(conn: &Connection) -> Result<Vec<Collection>, Error> {
    let mut out: Vec<Collection> = conn
        .prepare_cached("SELECT title, value FROM user_games WHERE system = ?1 AND key = ?2 ORDER BY title")?
        .query_map(params![NO_SYSTEM, COLLECTION], |r| {
            let search: String = r.get(1)?;
            Ok(Collection {
                name: r.get(0)?,
                search: Some(search).filter(|s| !s.is_empty()),
                games: Vec::new(),
            })
        })?
        .collect::<Result<_, _>>()?;
    let mut stmt = conn.prepare_cached(
        "SELECT key, system, title FROM user_games WHERE key LIKE 'in:%' ORDER BY system, title",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
        ))
    })?;
    for row in rows {
        let (key, system, title) = row?;
        if let Some(c) = out
            .iter_mut()
            .find(|c| key.strip_prefix(IN) == Some(c.name.as_str()))
        {
            c.games.push((system, title));
        }
    }
    Ok(out)
}
