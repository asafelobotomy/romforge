//! A system's DATs from a TOSEC release: hundreds of them for some systems
//! (Commodore C64's), so Stop is heard between DATs. A release counts as in
//! only once all its DATs for the system are (a `tosec:done:` row holding
//! the release's URL, emptied when a run starts); a run stopped halfway
//! goes on where it stopped, the DATs already in passed over.

use rusqlite::{Connection, OptionalExtension, params};

use super::super::dat_import::forget_stale_serials;
use crate::{Error, ImportedDat, Library, fetch};

/// The source paths of a TOSEC release's DATs for `name`, and the part
/// every release's paths for it share.
fn tosec_paths(url: &str, name: &str) -> (String, String) {
    (format!("{url}#TOSEC/{name} - "), format!("#TOSEC/{name} - "))
}

fn done_key(system_key: &str, name: &str) -> String {
    format!("tosec:done:{system_key}:{name}")
}

/// Whether the release at `url` is all in for `name` (and no older one is
/// left). A library from before the marker: when any DAT of it is in (a
/// run then couldn't stop halfway).
fn all_in(conn: &Connection, system_key: &str, name: &str, url: &str) -> Result<bool, Error> {
    let marker: Option<String> = conn
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            [done_key(system_key, name)],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(m) = marker {
        return Ok(m == url);
    }
    let (prefix, part) = tosec_paths(url, name);
    let (have, older): (bool, bool) = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM dats WHERE substr(source_path, 1, length(?1)) = ?1),
                EXISTS (SELECT 1 FROM dats WHERE substr(source_path, 1, length(?2)) = ?2
                          AND instr(source_path, ?3) > 0
                          AND substr(source_path, 1, length(?1)) <> ?1)",
        params![prefix, fetch::TOSEC_BASE, part],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok(have && !older)
}

fn mark(conn: &Connection, system_key: &str, name: &str, value: &str) -> Result<(), Error> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![done_key(system_key, name), value],
    )?;
    Ok(())
}

impl Library {
    /// Every DAT of the latest TOSEC release for `name`; empty when that
    /// release is already all in (the pack isn't fetched then).
    pub(super) fn download_tosec(
        &mut self,
        system_key: &str,
        name: &str,
        each: &mut dyn FnMut(usize, usize),
    ) -> Result<Vec<ImportedDat>, Error> {
        let url = fetch::tosec_pack_url()?;
        if all_in(&self.conn, system_key, name, &url)? {
            return Ok(Vec::new());
        }
        let pack = fetch::tosec_pack(&url)?;
        let dats = fetch::tosec_dats(&pack, name)?;
        self.import_tosec(system_key, name, &url, dats, each)
    }

    /// Import `dats`, the release at `url`'s for `name`. Every DAT is tried
    /// even if one fails; Stop ends it between DATs
    /// ([`crate::job::stop_asked`]) and what is in stays.
    pub(super) fn import_tosec(
        &mut self,
        system_key: &str,
        name: &str,
        url: &str,
        dats: Vec<fetch::DatBytes>,
        each: &mut dyn FnMut(usize, usize),
    ) -> Result<Vec<ImportedDat>, Error> {
        if dats.is_empty() {
            return Err(Error::Dat(format!("the TOSEC pack has no {name} DATs")));
        }
        mark(&self.conn, system_key, name, "")?;
        self.batch(|lib| {
            let total = dats.len();
            let mut imported = Vec::new();
            let mut failed = Vec::new();
            each(0, total);
            for (i, d) in dats.into_iter().enumerate() {
                crate::job::check_stop()?;
                let member = d.member.unwrap_or_default();
                let source = format!("{url}#{member}");
                let there = lib
                    .conn
                    .prepare_cached("SELECT 1 FROM dats WHERE source_path = ?1")?
                    .exists([&source])?;
                if !there {
                    match lib.import_dat_bytes(&d.bytes, &source, Some(system_key)) {
                        Ok(i) => imported.push(i),
                        Err(e) => failed.push(format!("{member}: {e}")),
                    }
                }
                each(i + 1, total);
            }
            if !failed.is_empty() {
                return Err(Error::Dat(format!(
                    "{} of {total} TOSEC {name} DATs failed ({} imported): {}",
                    failed.len(),
                    imported.len(),
                    failed.join("; ")
                )));
            }
            if forget_older_tosec(&mut lib.conn, url, name)? > 0 {
                lib.batch_dirty = true;
            }
            mark(&lib.conn, system_key, name, url)?;
            Ok(imported)
        })
    }
}

/// Remove `name`'s DATs from TOSEC releases other than `url`'s: once a
/// release is fully in, what it dropped or renamed goes too. A folder
/// scoped to one of those DATs follows the new release's DAT of the same
/// name, else keeps that DAT's system as its scope (never widening to
/// all DATs). All in one transaction, with identify marked as due.
pub(super) fn forget_older_tosec(conn: &mut Connection, url: &str, name: &str) -> Result<usize, Error> {
    let (prefix, part) = tosec_paths(url, name);
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let old: Vec<(i64, String, Option<i64>)> = tx
        .prepare(
            "SELECT dat_id, name, system_id FROM dats WHERE substr(source_path, 1, length(?2)) = ?2
               AND instr(source_path, ?3) > 0 AND substr(source_path, 1, length(?1)) <> ?1",
        )?
        .query_map(params![prefix, fetch::TOSEC_BASE, part], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?
        .collect::<Result<_, _>>()?;
    for (old_id, old_name, old_system) in &old {
        let new_id: Option<i64> = tx.query_row(
            "SELECT max(dat_id) FROM dats WHERE name = ?1 AND substr(source_path, 1, length(?2)) = ?2",
            params![old_name, prefix],
            |r| r.get(0),
        )?;
        match new_id {
            Some(new_id) => tx.execute(
                "UPDATE scan_roots SET dat_id = ?1 WHERE dat_id = ?2",
                [new_id, *old_id],
            )?,
            None => tx.execute(
                "UPDATE scan_roots SET dat_id = NULL, system_id = coalesce(system_id, ?2)
                 WHERE dat_id = ?1",
                params![old_id, old_system],
            )?,
        };
        tx.execute("DELETE FROM dats WHERE dat_id = ?1", [old_id])?;
    }
    if !old.is_empty() {
        forget_stale_serials(&tx)?;
        super::super::open::mark_needs_identify(&tx)?;
    }
    tx.commit()?;
    Ok(old.len())
}

#[cfg(test)]
mod tests;
