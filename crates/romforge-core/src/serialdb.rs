//! Emulators' game databases by disc serial (metadata sources step 5,
//! 2026-12-17):
//!
//! - PCSX2's `GameIndex.yaml` (PlayStation 2; GPL-3.0, the emulator's own
//!   licence): the native title of a Japanese game and how well PCSX2
//!   runs it. Fetched at run time from PCSX2's repository like libretro's
//!   files, never shipped; indexed in `<cache>/pcsx2.sqlite`.
//! - DuckStation's `gamedb.yaml` (PlayStation; CC BY-NC-ND 4.0): developer,
//!   publisher, release date, genre, players, analog and rumble, the
//!   native title and DuckStation's compatibility rating. Its licence
//!   forbids passing it on, so, like LaunchBox, the user downloads it from
//!   inside romforge (Databases, [`crate::extdb::ExtDb::DuckStation`]),
//!   and it fills only what the open sources leave empty.
//!
//! A game is found by any of its serials: its DATs' (Redump), its files'
//! headers', and the ones it was named by.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, params};

use crate::{Error, dat, fetch};

#[cfg(test)]
mod tests;
pub mod yaml;

pub const PCSX2_URL: &str =
    "https://raw.githubusercontent.com/PCSX2/pcsx2/master/bin/resources/GameIndex.yaml";
pub const DUCKSTATION_URL: &str =
    "https://raw.githubusercontent.com/stenzek/duckstation/master/data/resources/gamedb.yaml";
/// The source PCSX2's values are stored under.
pub const PCSX2: &str = "pcsx2";
/// The source DuckStation's values are stored under.
pub const DUCKSTATION: &str = "duckstation";
const PCSX2_INDEX: &str = "pcsx2.sqlite";
/// How often PCSX2's file is asked about (seconds).
const CHECK_EVERY: i64 = 24 * 3600;

/// What a database says of one game (one or more serials).
#[derive(Debug, Default, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Entry {
    /// As written (`SLUS-20062`).
    pub serials: Vec<String>,
    /// Its title in another script, when the database has it.
    pub native: Option<String>,
    pub publisher: Option<String>,
    pub developer: Option<String>,
    /// `YYYY-MM-DD`.
    pub release: Option<String>,
    /// `Action, Shooter`.
    pub genre: Option<String>,
    /// Most players.
    pub players: Option<u32>,
    pub analog: bool,
    pub rumble: bool,
    /// How well the emulator runs it, in words (`PCSX2: Playable`).
    pub compat: Option<String>,
}

impl Entry {
    /// The `game_meta` fields it gives.
    pub fn fields(&self) -> Vec<(&'static str, String)> {
        let mut out: Vec<(&'static str, String)> = Vec::new();
        out.extend(self.publisher.clone().map(|v| ("publisher", v)));
        out.extend(self.developer.clone().map(|v| ("developer", v)));
        out.extend(self.genre.clone().map(|v| ("genre", v)));
        out.extend(self.players.map(|n| ("users", n.to_string())));
        if let Some(d) = &self.release {
            out.extend(
                crate::enrich::release_fields([(d.as_str(), "")])
                    .into_iter()
                    .filter(|(f, _)| *f != "releases"),
            );
        }
        if self.analog {
            out.push(("analog", "1".into()));
        }
        if self.rumble {
            out.push(("rumble", "1".into()));
        }
        out.extend(self.native.clone().map(|v| ("original_title", v)));
        out.extend(self.compat.clone().map(|v| ("emulation", v)));
        out
    }
}

/// A serial as a database writes it: letters, a dash or underscore, digits.
fn is_serial(s: &str) -> bool {
    let key = dat::serial_key(s);
    key.len() >= 7
        && key.len() <= 12
        && key.starts_with(|c: char| c.is_ascii_alphabetic())
        && !s.starts_with("HASH-")
}

fn text(v: Option<&str>) -> Option<String> {
    v.map(str::trim).filter(|v| !v.is_empty()).map(str::to_owned)
}

/// PCSX2's GameIndex: native title (when `name-en` is the English one)
/// and compatibility.
pub fn parse_pcsx2(yaml: &str) -> Vec<Entry> {
    const COMPAT: [&str; 7] = [
        "Unknown", "Nothing", "Intro", "Menus", "In-game", "Playable", "Perfect",
    ];
    yaml::parse(yaml)
        .into_iter()
        .filter(|n| is_serial(&n.key))
        .map(|n| {
            let native = text(n.value("name")).filter(|t| !t.is_ascii() && n.get("name-en").is_some());
            let compat = n
                .value("compat")
                .and_then(|c| c.parse::<usize>().ok())
                .filter(|c| (1..COMPAT.len()).contains(c))
                .map(|c| format!("PCSX2: {}", COMPAT[c]));
            Entry {
                serials: vec![n.key.clone()],
                native,
                compat,
                ..Entry::default()
            }
        })
        .filter(|e| e.native.is_some() || e.compat.is_some())
        .collect()
}

/// DuckStation's gamedb.
pub fn parse_duckstation(yaml: &str) -> Vec<Entry> {
    yaml::parse(yaml)
        .into_iter()
        .filter(|n| is_serial(&n.key))
        .map(|n| {
            let mut serials = vec![n.key.clone()];
            if let Some(codes) = n.get("codes") {
                serials.extend(codes.items.iter().filter(|c| is_serial(c)).cloned());
            }
            serials.dedup();
            let controllers = n
                .get("controllers")
                .map(|c| c.items.as_slice())
                .unwrap_or_default();
            let genre = text(n.value("metadata.genre"))
                .filter(|g| !g.contains("DEMO"))
                .map(|g| g.split('/').map(str::trim).collect::<Vec<_>>().join(", "));
            let compat = n.value("compatibility.rating").and_then(|r| {
                Some(match r {
                    "NoIssues" => "DuckStation: No issues",
                    "GraphicalAudioIssues" => "DuckStation: Graphical or audio issues",
                    "CrashesInGame" => "DuckStation: Crashes in game",
                    "CrashesInIntro" => "DuckStation: Crashes in intro",
                    "DoesntBoot" => "DuckStation: Doesn't boot",
                    _ => return None,
                })
            });
            Entry {
                serials,
                native: text(n.value("localizedName")).filter(|t| !t.is_ascii()),
                publisher: text(n.value("metadata.publisher")),
                developer: text(n.value("metadata.developer")),
                release: text(n.value("metadata.releaseDate")).filter(|d| d.len() >= 4),
                genre,
                players: n
                    .value("metadata.maxPlayers")
                    .and_then(|p| p.parse().ok())
                    .filter(|p| *p > 0),
                analog: controllers
                    .iter()
                    .any(|c| c == "AnalogController" || c == "AnalogJoystick"),
                rumble: n.value("metadata.vibration") == Some("true"),
                compat: compat.map(str::to_owned),
            }
        })
        .collect()
}

/// A new index (or an emptied one) at `path`.
pub fn create(path: &Path) -> Result<Connection, Error> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let conn = Connection::open(path)?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS entries (key TEXT PRIMARY KEY, data TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS fetched (url TEXT PRIMARY KEY, validator TEXT, checked_at INTEGER NOT NULL);",
    )?;
    Ok(conn)
}

/// Replace the index's entries; how many serials were stored.
pub fn store(index: &mut Connection, entries: &[Entry]) -> Result<usize, Error> {
    let tx = index.transaction()?;
    tx.execute("DELETE FROM entries", [])?;
    let mut n = 0;
    {
        let mut put = tx.prepare("INSERT OR IGNORE INTO entries (key, data) VALUES (?1, ?2)")?;
        for e in entries {
            let data = serde_json::to_string(e).map_err(|e| Error::Dat(e.to_string()))?;
            for s in &e.serials {
                n += put.execute(params![dat::serial_key(s), data])?;
            }
        }
    }
    tx.commit()?;
    Ok(n)
}

/// The entry of the first of `keys` (serial keys) the index has.
pub fn lookup(index: &Connection, keys: &[String]) -> Result<Option<Entry>, Error> {
    let mut stmt = index.prepare_cached("SELECT data FROM entries WHERE key = ?1")?;
    for k in keys {
        if let Some(data) = stmt.query_row([k], |r| r.get::<_, String>(0)).optional()? {
            return Ok(serde_json::from_str(&data).ok());
        }
    }
    Ok(None)
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// PCSX2's index, brought up to date from `url` (asked at most once a day
/// unless `force`; downloaded again only when it changed).
pub fn refresh_pcsx2(cache: &Path, url: &str, force: bool) -> Result<Connection, Error> {
    let mut index = create(&cache.join(PCSX2_INDEX))?;
    let had: Option<(Option<String>, i64)> = index
        .query_row(
            "SELECT validator, checked_at FROM fetched WHERE url = ?1",
            [url],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    if !force && had.as_ref().is_some_and(|(_, at)| now() - at < CHECK_EVERY) {
        return Ok(index);
    }
    let since = had.as_ref().and_then(|(v, _)| v.clone());
    let validator = match fetch::get_if_changed(url, since.as_deref())? {
        Some(fetch::Fetched::Unchanged) => since,
        Some(fetch::Fetched::Body(body, validator)) => {
            store(&mut index, &parse_pcsx2(&String::from_utf8_lossy(&body)))?;
            validator
        }
        None => return Err(Error::Http(format!("{}: HTTP 404", fetch::short(url)))),
    };
    index.execute(
        "INSERT OR REPLACE INTO fetched (url, validator, checked_at) VALUES (?1, ?2, ?3)",
        params![url, validator, now()],
    )?;
    Ok(index)
}

/// A game's serial keys: its DATs' and lists', and its files' headers' (the
/// files a DAT matched or you named it by), each once.
pub fn game_keys(conn: &Connection, system_id: i64, title: &str) -> Result<Vec<String>, Error> {
    let mut keys: Vec<String> = conn
        .prepare_cached("SELECT DISTINCT key FROM serials WHERE system_id = ?1 AND title = ?2")?
        .query_map(params![system_id, title], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let headers: Vec<String> = conn
        .prepare_cached(concat!(
            "SELECT f.id_serial FROM files f JOIN matches m ON m.file_id = f.file_id AND m.via IN ",
            crate::report::strong!(),
            " JOIN roms r ON r.rom_id = m.rom_id JOIN games g ON g.game_id = r.game_id
              JOIN dats d ON d.dat_id = g.dat_id
             WHERE d.system_id = ?1 AND g.name = ?2 AND f.id_serial IS NOT NULL
             UNION SELECT f.id_serial FROM manual_ids mi JOIN files f ON f.sha1 = mi.sha1 AND f.size = mi.size
             WHERE mi.system_id = ?1 AND mi.title = ?2 AND f.id_serial IS NOT NULL"
        ))?
        .query_map(params![system_id, title], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for h in headers {
        let k = dat::serial_key(&h);
        if !keys.contains(&k) {
            keys.push(k);
        }
    }
    Ok(keys)
}
