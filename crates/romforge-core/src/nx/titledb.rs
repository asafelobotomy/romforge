//! blawar/titledb (MIT; metadata sources step 4, 2026-12-17): the Nintendo
//! eShop's listing of each Switch title, by title ID. Switch has no DAT
//! and GameTDB's Switch list has no title IDs; an NSP's ticket gives the
//! title ID ([`crate::ident`]), and this gives the name, publisher,
//! release date, genres, players, description and the eShop's icon,
//! banner and screenshots.
//!
//! Three regional files are read, best name first: `US.en`, `GB.en`,
//! `JP.ja` (a third of the titles are in Japan's eShop alone). Each is
//! about 90 MB of JSON (26 MB as sent, gzip), so they are not kept: only
//! a small index of the applications (title IDs ending `000`; updates and
//! DLC aside) in `<cache>/titledb.sqlite`, with each file's validator.
//! A file is asked about at most once a day, and downloaded again only
//! when it changed. The index can be deleted at any time.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, params};

use crate::{Error, fetch};

pub const BASE: &str = "https://raw.githubusercontent.com/blawar/titledb/master";
/// The regional files, best name first.
pub const FILES: [&str; 3] = ["US.en", "GB.en", "JP.ja"];
/// The source values from it are stored under.
pub const SOURCE: &str = "titledb";
const INDEX: &str = "titledb.sqlite";
/// How often a file is asked about (seconds).
const CHECK_EVERY: i64 = 24 * 3600;

/// One application's listing.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Title {
    /// 16 hex digits, upper case.
    pub id: String,
    pub name: String,
    pub publisher: Option<String>,
    /// `YYYYMMDD`.
    pub release: Option<u32>,
    pub description: Option<String>,
    pub genres: Vec<String>,
    pub players: Option<u32>,
    pub icon: Option<String>,
    pub banner: Option<String>,
    pub screenshots: Vec<String>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Raw {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    publisher: Option<String>,
    #[serde(default)]
    release_date: Option<u32>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    category: Option<Vec<String>>,
    #[serde(default)]
    number_of_players: Option<u32>,
    #[serde(default)]
    icon_url: Option<String>,
    #[serde(default)]
    banner_url: Option<String>,
    #[serde(default)]
    screenshots: Option<Vec<String>>,
    #[serde(default)]
    is_demo: bool,
}

/// Whether `id` is an application's title ID (not an update's or DLC's).
pub fn is_application(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|b| b.is_ascii_hexdigit()) && id.ends_with("000")
}

/// An eShop name as a game's title: without ™, ® and ©, spaces collapsed.
pub fn clean_name(s: &str) -> String {
    s.replace(['™', '®', '©'], "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// A picture's URL: a web address, nothing else.
fn web(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

/// The applications of one regional file. The eShop lists some titles
/// more than once (a demo; a later edition under the same ID, such as a
/// "Nintendo Switch 2 Edition"): the full game's first release is kept.
pub fn parse(json: &[u8]) -> Result<Vec<Title>, Error> {
    let raw: BTreeMap<String, Raw> =
        serde_json::from_slice(json).map_err(|e| Error::Dat(format!("titledb: {e}")))?;
    let mut best: BTreeMap<String, (bool, u32, Title)> = BTreeMap::new();
    for r in raw.into_values() {
        let Some(id) =
            r.id.map(|i| i.trim().to_ascii_uppercase())
                .filter(|i| is_application(i))
        else {
            continue;
        };
        let Some(name) = r.name.as_deref().map(clean_name).filter(|n| !n.is_empty()) else {
            continue;
        };
        let release = r.release_date.filter(|d| (19700101..=29991231).contains(d));
        let key = (r.is_demo, release.unwrap_or(u32::MAX));
        if best.get(&id).is_some_and(|(demo, date, _)| (*demo, *date) <= key) {
            continue;
        }
        let nonempty = |s: Option<String>| s.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
        let title = Title {
            id: id.clone(),
            name,
            publisher: nonempty(r.publisher),
            release,
            description: nonempty(r.description),
            genres: r.category.unwrap_or_default(),
            players: r.number_of_players.filter(|n| *n > 0),
            icon: r.icon_url.filter(|u| web(u)),
            banner: r.banner_url.filter(|u| web(u)),
            screenshots: r
                .screenshots
                .unwrap_or_default()
                .into_iter()
                .filter(|u| web(u))
                .collect(),
        };
        best.insert(id, (key.0, key.1, title));
    }
    Ok(best.into_values().map(|(_, _, t)| t).collect())
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// The index, made if missing.
pub fn open(cache: &Path) -> Result<Connection, Error> {
    std::fs::create_dir_all(cache)?;
    let conn = Connection::open(cache.join(INDEX))?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS files (
             name TEXT PRIMARY KEY, validator TEXT, checked_at INTEGER NOT NULL);
         CREATE TABLE IF NOT EXISTS titles (
             file TEXT NOT NULL, id TEXT NOT NULL, name TEXT NOT NULL, publisher TEXT,
             release INTEGER, description TEXT, genres TEXT, players INTEGER,
             icon TEXT, banner TEXT, screenshots TEXT, PRIMARY KEY (file, id));
         CREATE INDEX IF NOT EXISTS titles_id ON titles(id);",
    )?;
    Ok(conn)
}

/// Store a file's applications, replacing what it gave before.
pub fn store(
    index: &mut Connection,
    file: &str,
    titles: &[Title],
    validator: Option<&str>,
) -> Result<(), Error> {
    let tx = index.transaction()?;
    tx.execute("DELETE FROM titles WHERE file = ?1", [file])?;
    {
        let mut ins = tx.prepare(
            "INSERT OR REPLACE INTO titles
               (file, id, name, publisher, release, description, genres, players, icon, banner, screenshots)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        )?;
        for t in titles {
            ins.execute(params![
                file,
                t.id,
                t.name,
                t.publisher,
                t.release,
                t.description,
                serde_json::to_string(&t.genres).ok(),
                t.players,
                t.icon,
                t.banner,
                serde_json::to_string(&t.screenshots).ok(),
            ])?;
        }
    }
    tx.execute(
        "INSERT OR REPLACE INTO files (name, validator, checked_at) VALUES (?1, ?2, ?3)",
        params![file, validator, now()],
    )?;
    tx.commit()?;
    Ok(())
}

/// Bring the index up to date from `base` (each file at most once a day,
/// unless `force`), and open it. One line per file that couldn't be had
/// goes to `errors`; what the index held for it stays.
pub fn refresh(cache: &Path, base: &str, force: bool, errors: &mut Vec<String>) -> Result<Connection, Error> {
    let mut index = open(cache)?;
    for file in FILES {
        let had: Option<(Option<String>, i64)> = index
            .query_row(
                "SELECT validator, checked_at FROM files WHERE name = ?1",
                [file],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if !force && had.as_ref().is_some_and(|(_, at)| now() - at < CHECK_EVERY) {
            continue;
        }
        let url = format!("{base}/{file}.json");
        let since = had.as_ref().and_then(|(v, _)| v.as_deref());
        match fetch::get_if_changed(&url, since) {
            Ok(Some(fetch::Fetched::Unchanged)) => {
                index.execute(
                    "UPDATE files SET checked_at = ?2 WHERE name = ?1",
                    params![file, now()],
                )?;
            }
            Ok(Some(fetch::Fetched::Body(body, validator))) => match parse(&body) {
                Ok(titles) => store(&mut index, file, &titles, validator.as_deref())?,
                Err(e) => errors.push(format!("titledb {file}: {e}")),
            },
            Ok(None) => errors.push(format!("titledb {file}: not found at {url}")),
            Err(e) => errors.push(format!("titledb {file}: {e}")),
        }
    }
    Ok(index)
}

/// What the index knows of `id`: its listing from the best file that has
/// it, and its Japanese name when that is in another script.
pub fn lookup(index: &Connection, id: &str) -> Result<Option<(Title, Option<String>)>, Error> {
    let id = id.to_ascii_uppercase();
    let mut stmt = index.prepare_cached(
        "SELECT file, name, publisher, release, description, genres, players, icon, banner, screenshots
         FROM titles WHERE id = ?1",
    )?;
    let mut rows: Vec<(usize, Title)> = stmt
        .query_map([&id], |r| {
            let file: String = r.get(0)?;
            let list = |s: Option<String>| -> Vec<String> {
                s.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
            };
            Ok((
                FILES.iter().position(|f| *f == file).unwrap_or(FILES.len()),
                Title {
                    id: id.clone(),
                    name: r.get(1)?,
                    publisher: r.get(2)?,
                    release: r.get(3)?,
                    description: r.get(4)?,
                    genres: list(r.get(5)?),
                    players: r.get(6)?,
                    icon: r.get(7)?,
                    banner: r.get(8)?,
                    screenshots: list(r.get(9)?),
                },
            ))
        })?
        .collect::<Result<_, _>>()?;
    rows.sort_by_key(|(i, _)| *i);
    let japanese = rows
        .iter()
        .find(|(i, _)| FILES.get(*i) == Some(&"JP.ja"))
        .map(|(_, t)| t.name.clone());
    let Some((_, best)) = rows.into_iter().next() else {
        return Ok(None);
    };
    let original = japanese.filter(|j| !j.is_ascii() && *j != best.name);
    Ok(Some((best, original)))
}

/// Every application's best name: (title ID, name).
pub fn names(index: &Connection) -> Result<Vec<(String, String)>, Error> {
    let mut out: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let mut stmt = index.prepare("SELECT file, id, name FROM titles")?;
    for row in stmt.query_map([], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get(2)?))
    })? {
        let (file, id, name) = row?;
        let rank = FILES.iter().position(|f| *f == file).unwrap_or(FILES.len());
        match out.get(&id) {
            Some((had, _)) if *had <= rank => {}
            _ => {
                out.insert(id, (rank, name));
            }
        }
    }
    Ok(out.into_iter().map(|(id, (_, name))| (id, name)).collect())
}

#[cfg(test)]
mod tests;
