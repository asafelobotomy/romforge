//! The validators servers gave for the lists romforge downloaded (DATs,
//! serial lists, clone lists), kept in `settings` as `http:<url>`, so the
//! next download asks first whether the list changed
//! ([`fetch::get_if_changed`]). One is sent only while what it was the
//! validator of is still in the library: a removed DAT is fetched whole.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{Error, ImportedDat, Library, fetch, systems};

fn key(url: &str) -> String {
    format!("http:{url}")
}

/// The validator kept for `url`.
pub(crate) fn kept(conn: &Connection, url: &str) -> Result<Option<String>, Error> {
    Ok(conn
        .query_row("SELECT value FROM settings WHERE key = ?1", [key(url)], |r| {
            r.get(0)
        })
        .optional()?)
}

/// Keep `validator` for `url` (none: forget the old one).
pub(crate) fn keep(conn: &Connection, url: &str, validator: Option<&str>) -> Result<(), Error> {
    match validator {
        Some(v) => conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key(url), v],
        )?,
        None => conn.execute("DELETE FROM settings WHERE key = ?1", [key(url)])?,
    };
    Ok(())
}

/// The validator to send for `url` when `there` (what it downloaded is
/// still in the library), else none.
pub(crate) fn since(conn: &Connection, url: &str, there: bool) -> Result<Option<String>, Error> {
    if !there {
        return Ok(None);
    }
    kept(conn, url)
}

/// A changed list's body and its server's new validator.
pub(super) type Changed = (Vec<u8>, Option<String>);

impl Library {
    /// The validator to send for the one-file DAT at `url` imported for
    /// `system_key`, while that DAT is in.
    pub(super) fn dat_since(&self, system_key: &str, url: &str) -> Result<Option<String>, Error> {
        let system = systems::by_key(system_key).map(|s| s.id);
        let there = self
            .conn
            .prepare_cached("SELECT 1 FROM dats WHERE source_path = ?1 AND system_id IS ?2")?
            .exists(params![url, system])?;
        since(&self.conn, url, there)
    }

    /// The DAT already imported from `url`, as an unchanged import (the
    /// server said it hasn't changed).
    pub(super) fn unchanged_dat(&self, url: &str) -> Result<ImportedDat, Error> {
        let (dat_id, name, system, header_hint, games, roms): (
            i64,
            String,
            Option<i64>,
            Option<String>,
            i64,
            i64,
        ) = self.conn.query_row(
            "SELECT d.dat_id, d.name, d.system_id, d.header_hint,
                        (SELECT count(*) FROM games g WHERE g.dat_id = d.dat_id),
                        (SELECT count(*) FROM roms r JOIN games g ON g.game_id = r.game_id
                          WHERE g.dat_id = d.dat_id)
                 FROM dats d WHERE d.source_path = ?1 ORDER BY d.dat_id DESC LIMIT 1",
            [url],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )?;
        Ok(ImportedDat {
            dat_id,
            name,
            system: system.and_then(systems::by_id).map(|s| s.key),
            header_hint,
            games: games as usize,
            roms: roms as usize,
            replaced: None,
            unchanged: true,
        })
    }

    /// A list at `url` (serials, a clone list) fetched only if it changed
    /// since it was stored (`there`: what it stored is still in). `None`:
    /// unchanged, or not on the server.
    pub(super) fn changed_list(&self, url: &str, there: bool) -> Result<Option<Changed>, Error> {
        let since = since(&self.conn, url, there)?;
        Ok(match fetch::get_if_changed(url, since.as_deref())? {
            Some(fetch::Fetched::Body(b, v)) => Some((b, v)),
            _ => None,
        })
    }
}
