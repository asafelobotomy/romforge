//! Switch titles' names from blawar/titledb ([`crate::nx::titledb`]),
//! stored as serials: an NSP's title ID then names a Search suggestion.

use rusqlite::{Connection, params};

use crate::nx::titledb;
use crate::{Error, Library, systems};

impl Library {
    /// Bring the titledb index up to date (in the cache folder) and store
    /// its names as `system_key`'s serials. Returns how many were stored;
    /// a file that couldn't be had is an error only when the index has
    /// nothing at all.
    pub fn download_titledb(&mut self, system_key: &str) -> Result<usize, Error> {
        let mut errors = Vec::new();
        let index = titledb::refresh(
            &crate::enrich::default_cache_dir(),
            titledb::BASE,
            false,
            &mut errors,
        )?;
        let n = self.store_titledb(system_key, &index)?;
        match errors.into_iter().next() {
            Some(e) if n == 0 => Err(Error::Http(e)),
            _ => Ok(n),
        }
    }

    /// Store the index's names as `system_key`'s serials (source
    /// `titledb`), replacing what it stored before.
    pub fn store_titledb(&mut self, system_key: &str, index: &Connection) -> Result<usize, Error> {
        let system =
            systems::by_key(system_key).ok_or_else(|| Error::UnknownSystem(system_key.to_owned()))?;
        let names = titledb::names(index)?;
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM serials WHERE system_id = ?1 AND source = ?2",
            params![system.id, titledb::SOURCE],
        )?;
        let mut n = 0;
        {
            let mut put = tx.prepare(
                "INSERT OR IGNORE INTO serials (system_id, title, serial, key, source) VALUES (?1, ?2, ?3, ?3, ?4)",
            )?;
            for (id, name) in &names {
                n += put.execute(params![system.id, name, id, titledb::SOURCE])?;
            }
        }
        tx.commit()?;
        Ok(n)
    }
}
