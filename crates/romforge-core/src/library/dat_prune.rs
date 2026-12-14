//! Removing the DATs of systems you have no files for (a library that
//! downloaded every system's keeps only what it uses), and giving the
//! space removed DATs leave back to the disk.

use rusqlite::params;

use super::dat_import::forget_stale_serials;
use super::lists::systems_with_files;
use crate::{Error, Library, systems};

/// A system with DATs imported and no file of yours.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct UnusedDats {
    pub key: &'static str,
    pub name: &'static str,
    pub dats: usize,
    pub roms: usize,
}

impl Library {
    /// The systems whose DATs are in but that you have no files for
    /// ([`crate::recognise`] and what was matched or scanned for them).
    pub fn unused_dat_systems(&self) -> Result<Vec<UnusedDats>, Error> {
        let have = systems_with_files(&self.conn)?;
        let mut stmt = self.conn.prepare(
            "SELECT d.system_id, count(DISTINCT d.dat_id), count(r.rom_id)
             FROM dats d LEFT JOIN games g ON g.dat_id = d.dat_id
             LEFT JOIN roms r ON r.game_id = g.game_id
             WHERE d.system_id IS NOT NULL GROUP BY d.system_id",
        )?;
        let mut out: Vec<UnusedDats> = stmt
            .query_map([], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?))
            })?
            .filter_map(|row| {
                let (id, dats, roms) = row.ok()?;
                let s = systems::by_id(id)?;
                (!have.contains(s.key)).then_some(UnusedDats {
                    key: s.key,
                    name: s.name,
                    dats: dats as usize,
                    roms: roms as usize,
                })
            })
            .collect();
        out.sort_by(|a, b| b.roms.cmp(&a.roms).then(a.name.cmp(b.name)));
        Ok(out)
    }

    /// Remove every DAT of these systems (keys), with their serial and
    /// clone lists. A folder scanned against one of the DATs keeps the
    /// DAT's system as its scope. Downloading them again later brings them
    /// back whole. Returns how many DATs went.
    pub fn remove_dats_of(&mut self, keys: &[&str]) -> Result<usize, Error> {
        let ids = keys
            .iter()
            .map(|k| {
                systems::by_key(k)
                    .map(|s| s.id)
                    .ok_or_else(|| Error::UnknownSystem((*k).to_owned()))
            })
            .collect::<Result<Vec<i64>, _>>()?;
        self.batch(|lib| {
            let tx = lib
                .conn
                .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            let mut gone = 0;
            for (id, key) in ids.iter().zip(keys) {
                tx.execute(
                    "UPDATE scan_roots SET system_id = coalesce(system_id, ?1), dat_id = NULL
                     WHERE dat_id IN (SELECT dat_id FROM dats WHERE system_id = ?1)",
                    [id],
                )?;
                gone += tx.execute("DELETE FROM dats WHERE system_id = ?1", [id])?;
                tx.execute("DELETE FROM serials WHERE system_id = ?1", [id])?;
                tx.execute("DELETE FROM clone_groups WHERE system_id = ?1", [id])?;
                // A TOSEC release counts as in no more.
                tx.execute(
                    "DELETE FROM settings WHERE substr(key, 1, length(?1)) = ?1",
                    params![format!("tosec:done:{key}:")],
                )?;
            }
            if gone > 0 {
                forget_stale_serials(&tx)?;
                super::open::mark_needs_identify(&tx)?;
                lib.batch_dirty = true;
            }
            tx.commit()?;
            Ok(gone)
        })
    }
}

#[cfg(test)]
mod tests;
