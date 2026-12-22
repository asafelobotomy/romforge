//! Milestone 9, second stage: art from sources beyond libretro's
//! thumbnails. Two are free, with no key (house rule 10's tier 1), and
//! are asked first, before libretro (their pictures are larger):
//!
//! - [`adb`], the Arcade Database, for arcade sets: pictures, video snaps,
//!   manuals and text.
//! - [`gametdb`] by the header's serial (GameCube, Wii, DS).
//!
//! The rest need the owner's keys (ScreenScraper is tier 2, SteamGridDB
//! and IGDB tier 3), and only fill what libretro doesn't have (they are
//! asked after it, and before the downloaded LaunchBox database, which
//! fills only what is left):
//!
//! - [`screenscraper`] by the ROM's hashes: pictures and text.
//! - [`steamgriddb`] by title: hero, logo, icon.
//! - [`igdb`] by title and platform: cover, artwork, screenshot, summary.
//!
//! After them, [`pscovers`]: PlayStation and PlayStation 2 covers and 3D
//! boxes by serial, keyless but published without a licence.

use rusqlite::{Connection, OptionalExtension, params};

use crate::Error;
use crate::enrich::ArtFound;
use crate::fetch;
use crate::settings::Keys;
use crate::systems::System;

mod adb;
pub use adb::manual_url as adb_manual_url;
mod credentials;
mod gametdb;
mod igdb;
mod pscovers;
mod screenscraper;
mod steamgriddb;
pub use credentials::{download_url, without_credentials};

/// Where each source lives (changed only in tests).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bases {
    pub screenscraper: String,
    pub steamgriddb: String,
    pub igdb_token: String,
    pub igdb: String,
    pub igdb_images: String,
    /// The Arcade Database's scraper service.
    pub adb: String,
    /// GameTDB's art server.
    pub gametdb: String,
    /// Where xlenore's PlayStation cover collections are.
    pub pscovers: String,
}

impl Default for Bases {
    fn default() -> Self {
        Bases {
            screenscraper: "https://api.screenscraper.fr/api2".into(),
            steamgriddb: "https://www.steamgriddb.com/api/v2".into(),
            igdb_token: "https://id.twitch.tv/oauth2/token".into(),
            igdb: "https://api.igdb.com/v4".into(),
            igdb_images: "https://images.igdb.com/igdb/image/upload".into(),
            adb: "https://adb.arcadeitalia.net".into(),
            gametdb: "https://art.gametdb.com".into(),
            pscovers: "https://raw.githubusercontent.com/xlenore".into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Provider {
    /// The Arcade Database (free, no key): arcade sets by name.
    Adb,
    /// GameTDB (free, no key): Nintendo discs and DS cartridges by serial.
    GameTdb,
    ScreenScraper,
    SteamGridDb,
    Igdb,
    /// xlenore's PlayStation and PlayStation 2 covers by serial (no key;
    /// published without a licence, so asked last: house rule 10).
    PsCovers,
}

impl Provider {
    /// It has text for a game too (a synopsis, genres…), not only pictures.
    pub fn has_text(self) -> bool {
        matches!(self, Provider::ScreenScraper | Provider::Igdb | Provider::Adb)
    }

    /// Free and keyless (house rule 10's first tier): asked before
    /// libretro's thumbnails, for the pictures it has larger.
    pub fn is_free(self) -> bool {
        matches!(self, Provider::Adb | Provider::GameTdb)
    }

    pub fn name(self) -> &'static str {
        match self {
            Provider::Adb => "adb",
            Provider::GameTdb => "gametdb",
            Provider::ScreenScraper => "screenscraper",
            Provider::SteamGridDb => "steamgriddb",
            Provider::Igdb => "igdb",
            Provider::PsCovers => "pscovers",
        }
    }

    /// The sources usable for `system` with `keys`, in house rule 10 order.
    pub fn available(keys: &Keys, system: &System) -> Vec<Provider> {
        let mut out = Vec::new();
        if system.arcade {
            out.push(Provider::Adb);
        }
        if system
            .ident
            .iter()
            .any(|k| gametdb::PLATFORMS.iter().any(|(id, _)| id == k))
        {
            out.push(Provider::GameTdb);
        }
        if keys.screenscraper() && system.screenscraper.is_some() {
            out.push(Provider::ScreenScraper);
        }
        if keys.steamgriddb() {
            out.push(Provider::SteamGridDb);
        }
        if keys.igdb() && !system.igdb.is_empty() {
            out.push(Provider::Igdb);
        }
        if pscovers::folder(system).is_some() {
            out.push(Provider::PsCovers);
        }
        out
    }
}

/// One ROM of a game, for hash lookups.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RomRef {
    pub name: String,
    pub size: u64,
    pub crc32: String,
    pub md5: String,
    pub sha1: String,
}

/// The first matched (or hand-named) file of a game.
pub fn rom_for(conn: &Connection, system_id: i64, title: &str) -> Result<Option<RomRef>, Error> {
    let row = |r: &rusqlite::Row| -> rusqlite::Result<RomRef> {
        let path: String = r.get(0)?;
        let member: String = r.get(1)?;
        let shown = if member.is_empty() { path } else { member };
        Ok(RomRef {
            name: shown.rsplit('/').next().unwrap_or(&shown).to_owned(),
            size: r.get(2)?,
            crc32: r.get(3)?,
            md5: r.get(4)?,
            sha1: r.get(5)?,
        })
    };
    let hashed = conn
        .query_row(
            concat!(
                "SELECT f.path, f.member, f.size, f.crc32, f.md5, f.sha1
             FROM files f JOIN matches m ON m.file_id = f.file_id AND m.via IN ",
                crate::report::strong!(),
                "
             JOIN roms r ON r.rom_id = m.rom_id JOIN games g ON g.game_id = r.game_id
             JOIN dats d ON d.dat_id = g.dat_id
             WHERE d.system_id = ?1 AND g.name = ?2 AND f.status IN ",
                crate::report::holding!(),
                "
             ORDER BY f.size DESC LIMIT 1"
            ),
            params![system_id, title],
            row,
        )
        .optional()?;
    if hashed.is_some() {
        return Ok(hashed);
    }
    Ok(conn
        .query_row(
            "SELECT f.path, f.member, f.size, f.crc32, f.md5, f.sha1
             FROM files f JOIN manual_ids mi ON mi.sha1 = f.sha1 AND mi.size = f.size
             WHERE mi.system_id = ?1 AND mi.title = ?2 ORDER BY f.size DESC LIMIT 1",
            params![system_id, title],
            row,
        )
        .optional()?)
}

/// What one game needs looked up.
pub struct Job<'a> {
    pub system: &'a System,
    pub title: &'a str,
    pub rom: Option<RomRef>,
    /// Regions, best first (Settings): whose pictures come first.
    pub prefs: &'a [String],
    /// The language for text (Settings).
    pub language: &'a str,
    /// The game's release year, if known: tells same-named games apart.
    pub year: Option<i32>,
    /// Its serial from its file's header (GameTDB finds games by it).
    pub serial: Option<crate::ident::GameId>,
    /// Its serials' keys ([`crate::serialdb::game_keys`]), for a
    /// PlayStation game.
    pub serials: Vec<String>,
    /// Video snaps were asked for (Settings).
    pub video: bool,
}

/// What a source has for a game: its pictures, the best of each kind
/// first, and fields of text (`description`, `genre`…).
#[derive(Debug, Clone, Default)]
pub struct Found {
    pub art: Vec<ArtFound>,
    pub fields: Vec<(&'static str, String)>,
}

/// Remembers an IGDB token for the rest of a run.
#[derive(Default)]
pub struct Session {
    igdb_token: Option<String>,
}

/// What `provider` has for the job.
pub fn lookup(
    provider: Provider,
    keys: &Keys,
    bases: &Bases,
    session: &mut Session,
    job: &Job,
) -> Result<Found, Error> {
    match provider {
        Provider::Adb => adb::lookup(bases, job),
        Provider::GameTdb => gametdb::lookup(bases, job),
        Provider::ScreenScraper => screenscraper::lookup(keys, bases, job),
        Provider::SteamGridDb => steamgriddb::lookup(keys, bases, job),
        Provider::Igdb => igdb::lookup(keys, bases, session, job),
        Provider::PsCovers => Ok(pscovers::lookup(bases, job)),
    }
}

/// Whether `provider` has what it is asked by for `job` (a hashed ROM, a
/// serial, a key): one without is not asked, and not marked as asked.
pub fn can_ask(provider: Provider, keys: &Keys, job: &Job) -> bool {
    match provider {
        Provider::Adb => job.system.arcade,
        Provider::GameTdb => job.serial.is_some(),
        Provider::ScreenScraper => job.system.screenscraper.is_some() && job.rom.is_some(),
        Provider::SteamGridDb => keys.steamgriddb_key.is_some(),
        Provider::Igdb => keys.igdb_client_id.is_some() && keys.igdb_client_secret.is_some(),
        Provider::PsCovers => !job.serials.is_empty(),
    }
}

/// The serials of a game to ask [`Provider::PsCovers`] by (none for
/// another system's).
pub fn serials_for(conn: &Connection, system: &System, title: &str) -> Result<Vec<String>, Error> {
    match pscovers::folder(system) {
        Some(_) => crate::serialdb::game_keys(conn, system.id, title),
        None => Ok(Vec::new()),
    }
}

fn json(body: &[u8]) -> Result<serde_json::Value, Error> {
    serde_json::from_slice(body).map_err(|e| Error::Http(format!("unexpected answer: {e}")))
}

/// The header kinds GameTDB knows games of.
pub fn gametdb_kinds() -> impl Iterator<Item = &'static str> {
    gametdb::PLATFORMS.iter().map(|(k, _)| *k)
}

/// The serial a game's matched files' headers gave (GameTDB, by kind), the
/// first of those `kinds`.
pub fn serial_for(
    conn: &Connection,
    system_id: i64,
    title: &str,
    kinds: &[&str],
) -> Result<Option<crate::ident::GameId>, Error> {
    let mut stmt = conn.prepare_cached(concat!(
        "SELECT f.id_kind, f.id_serial, f.id_title, f.id_region, f.id_size, f.id_crc
         FROM files f JOIN matches m ON m.file_id = f.file_id AND m.via IN ",
        crate::report::strong!(),
        "
         JOIN roms r ON r.rom_id = m.rom_id JOIN games g ON g.game_id = r.game_id
         JOIN dats d ON d.dat_id = g.dat_id
         WHERE d.system_id = ?1 AND g.name = ?2 AND f.id_serial IS NOT NULL"
    ))?;
    let ids: Vec<crate::ident::GameId> = stmt
        .query_map(params![system_id, title], |r| {
            Ok(crate::ident::GameId::from_columns(
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
            ))
        })?
        .filter_map(|r| r.ok().flatten())
        .collect();
    let id = ids.into_iter().find(|id| kinds.contains(&id.kind));
    let wiiu = crate::systems::SYSTEMS
        .iter()
        .any(|s| s.id == system_id && s.ident.contains(&"wiiu"));
    if wiiu && kinds.contains(&"wiiu") {
        return wiiu_id(conn, system_id, title, id);
    }
    Ok(id)
}

/// GameTDB names Wii U files by game code and maker (`ARPE01`). A disc's
/// header has the code alone, and a game whose files no DAT matched has
/// no header read at all; the serial lists (libretro's Wii U list, from
/// GameTDB) give the title's whole ID. Taken only when it is the title's
/// one such ID and agrees with the header's code, if there is one.
fn wiiu_id(
    conn: &Connection,
    system_id: i64,
    title: &str,
    id: Option<crate::ident::GameId>,
) -> Result<Option<crate::ident::GameId>, Error> {
    let code = id
        .as_ref()
        .and_then(|i| i.serial.as_deref())
        .map(crate::dat::serial_key);
    if code.as_ref().is_some_and(|c| c.len() == 6) {
        return Ok(id);
    }
    let mut stmt = conn.prepare_cached(
        "SELECT DISTINCT key FROM serials WHERE system_id = ?1 AND title = ?2 AND length(key) = 6",
    )?;
    let mut full: Vec<String> = stmt
        .query_map(params![system_id, title], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    if let Some(c) = &code {
        full.retain(|k| k.starts_with(c.as_str()));
    }
    let [one] = full.as_slice() else {
        return Ok(id);
    };
    let mut id = id.unwrap_or(crate::ident::GameId {
        kind: "wiiu",
        ..Default::default()
    });
    id.serial = Some(one.clone());
    Ok(Some(id))
}
