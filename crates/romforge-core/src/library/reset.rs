//! Reset romforge ([`crate::reset`]): what each part holds, and wiping
//! the parts the owner picked.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, params};

use super::dat_import::forget_stale_serials;
use crate::reset::{Done, Part, PartInfo, empty_dir, measure};
use crate::{Error, Library, enrich, layout};

/// The `settings` rows that are the owner's settings (the rest of the
/// table is romforge's own bookkeeping: download validators, when lists
/// were checked, where the RomForge folder was). Every key
/// `settings::load` reads is here (a test reads its source to be sure).
pub(crate) const SETTING_KEYS: &[&str] = &[
    "source_dir",
    "library_dir",
    "keep_originals",
    "in_place",
    "staging_dir",
    "bios_leave_in_place",
    "screenscraper_dev_id",
    "screenscraper_dev_password",
    "screenscraper_user",
    "screenscraper_password",
    "steamgriddb_key",
    "igdb_client_id",
    "igdb_client_secret",
    "show_empty_media",
    "video_snaps",
    "region_flags",
    "scan_downloads",
    "scan_imports",
    "show_missing_versions",
    "auto_identify",
    "arcade_first",
    "platform_icons",
    "language",
    "threads",
    "list_age_days",
    "save_copies",
    "while_playing",
    "start_fullscreen",
    "attract_minutes",
    "screensaver_minutes",
    "music_dir",
    "music_volume",
    "music_shuffle",
    "fs_details",
    "fs_bookshelf",
    "regions",
    crate::themes::choice::KEY,
];

/// What Enrich (and the manual and Wikidata lookups) keep about games.
const METADATA_TABLES: &[&str] = &[
    "game_meta",
    "meta_checked",
    "art",
    "art_lookup",
    "credits",
    "series_members",
    "wikidata_match",
    "wikidata_candidates",
    "wikidata_searched",
    "wikidata_pictures",
    "manuals",
    "manual_ocr",
];

/// The `settings` rows saying which lists were checked or are in: gone
/// with the DATs, so the next download fetches them again.
const LIST_STAMPS: &[&str] = &["list:checked:%", "tosec:done:%"];

impl Library {
    /// What each part of Reset romforge holds now. Reads only.
    pub fn reset_preview(&self) -> Result<Vec<PartInfo>, Error> {
        Part::ALL
            .into_iter()
            .map(|part| {
                let dirs = self.reset_dirs(part);
                let available = !needs_home(part) || self.home.is_some();
                let (files, mut bytes) = dirs
                    .iter()
                    .map(|(d, _)| measure(d))
                    .fold((0, 0), |(n, b), (n2, b2)| (n + n2, b + b2));
                let rows = self.reset_rows(part)?;
                // Rows for what the library remembers, else files on disk.
                let mut items = if rows > 0 || !part.deletes_files() {
                    rows
                } else {
                    files
                };
                if !available {
                    (items, bytes) = (0, 0);
                }
                Ok(PartInfo {
                    part,
                    key: part.key(),
                    name: part.name(),
                    about: part.about(),
                    deletes_files: part.deletes_files(),
                    irreplaceable: part.irreplaceable(),
                    available,
                    items,
                    bytes,
                })
            })
            .collect()
    }

    /// Wipe `parts`, each on its own: one that fails says why in its
    /// [`Done`], and the others still go. The RomForge folder and the
    /// database file stay.
    pub fn reset(&mut self, parts: &[Part]) -> Result<Vec<Done>, Error> {
        let mut parts = parts.to_vec();
        parts.sort();
        parts.dedup();
        let mut out = Vec::new();
        for part in parts {
            let done = if needs_home(part) && self.home.is_none() {
                Err(Error::Settings("there is no RomForge folder".into()))
            } else {
                self.reset_one(part)
            };
            out.push(match done {
                Ok((items, bytes)) => Done {
                    part,
                    items,
                    bytes,
                    error: None,
                },
                Err(e) => Done {
                    part,
                    items: 0,
                    bytes: 0,
                    error: Some(e.to_string()),
                },
            });
        }
        Ok(out)
    }

    fn reset_one(&mut self, part: Part) -> Result<(u64, u64), Error> {
        let rows = self.reset_rows(part)?;
        let (mut files, mut bytes) = (0, 0);
        for (dir, keep_dirs) in self.reset_dirs(part) {
            let (n, b) = empty_dir(&dir, keep_dirs)?;
            files += n;
            bytes += b;
        }
        match part {
            Part::Settings => {
                let tx = self.conn.transaction()?;
                for key in SETTING_KEYS {
                    tx.execute("DELETE FROM settings WHERE key = ?1", [key])?;
                }
                tx.execute(
                    "DELETE FROM settings WHERE substr(key, 1, length(?1)) = ?1",
                    [crate::emusettings::PREFIX],
                )?;
                tx.commit()?;
            }
            Part::Library => {
                let tx = self.conn.transaction()?;
                // Files, their matches, patches and scan stamps go with
                // their folders.
                for t in ["scan_roots", "folder_games", "scummvm_ids"] {
                    tx.execute(&format!("DELETE FROM {t}"), [])?;
                }
                tx.commit()?;
            }
            Part::Games => {
                let games = self.home.as_ref().map(|h| h.games()).unwrap_or_default();
                forget_under(&mut self.conn, &games)?;
            }
            Part::Dats => self.batch(|lib| {
                let tx = lib
                    .conn
                    .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                // A folder scanned against one DAT keeps that DAT's system.
                tx.execute(
                    "UPDATE scan_roots SET system_id = coalesce(system_id,
                       (SELECT system_id FROM dats WHERE dats.dat_id = scan_roots.dat_id)), dat_id = NULL",
                    [],
                )?;
                tx.execute("DELETE FROM dats", [])?;
                tx.execute("DELETE FROM serials", [])?;
                tx.execute("DELETE FROM clone_groups", [])?;
                for like in LIST_STAMPS {
                    tx.execute("DELETE FROM settings WHERE key LIKE ?1", [like])?;
                }
                forget_stale_serials(&tx)?;
                super::open::mark_needs_identify(&tx)?;
                lib.batch_dirty = true;
                tx.commit()?;
                Ok::<_, Error>(())
            })?,
            Part::Metadata => {
                let tx = self.conn.transaction()?;
                for t in METADATA_TABLES {
                    tx.execute(&format!("DELETE FROM {t}"), [])?;
                }
                tx.commit()?;
            }
            Part::Databases | Part::Bios | Part::Saves | Part::Emulators => {}
        }
        crate::db::reclaim_space(&self.conn);
        Ok((if rows > 0 { rows } else { files }, bytes))
    }

    /// The folders a part empties, and whether their subfolders stay.
    fn reset_dirs(&self, part: Part) -> Vec<(PathBuf, bool)> {
        let home = self.home.as_ref();
        match part {
            Part::Settings | Part::Library => vec![],
            Part::Games => home.map(|h| vec![(h.games(), false)]).unwrap_or_default(),
            Part::Dats => vec![(
                enrich::default_cache_dir().join(enrich::metacache::METADAT_DIR),
                false,
            )],
            Part::Databases => self.extdb_dir().map(|d| vec![(d, false)]).unwrap_or_default(),
            Part::Metadata => vec![(
                match home {
                    Some(h) => h.media(),
                    None => enrich::default_cache_dir().join(layout::LOOSE_ART_DIR),
                },
                false,
            )],
            Part::Bios => home.map(|h| vec![(h.bios(), true)]).unwrap_or_default(),
            Part::Saves => home
                .map(|h| vec![(h.saves(), true), (h.states(), true), (h.screenshots(), true)])
                .unwrap_or_default(),
            Part::Emulators => home.map(|h| vec![(h.emulators(), true)]).unwrap_or_default(),
        }
    }

    /// How many rows of the library a part forgets.
    fn reset_rows(&self, part: Part) -> Result<u64, Error> {
        let count = |sql: &str| -> Result<u64, Error> { Ok(self.conn.query_row(sql, [], |r| r.get(0))?) };
        Ok(match part {
            Part::Settings => {
                let mut n = 0;
                for key in SETTING_KEYS {
                    n += self
                        .conn
                        .query_row("SELECT count(*) FROM settings WHERE key = ?1", [key], |r| {
                            r.get::<_, u64>(0)
                        })?;
                }
                n + self.conn.query_row(
                    "SELECT count(*) FROM settings WHERE substr(key, 1, length(?1)) = ?1",
                    [crate::emusettings::PREFIX],
                    |r| r.get::<_, u64>(0),
                )?
            }
            Part::Library => count("SELECT count(*) FROM files")?,
            Part::Dats => count("SELECT count(*) FROM dats")?,
            Part::Metadata => {
                count("SELECT count(*) FROM (SELECT DISTINCT system_id, title FROM meta_checked)")?
            }
            Part::Games | Part::Databases | Part::Bios | Part::Saves | Part::Emulators => 0,
        })
    }
}

/// Parts that empty a folder only the RomForge folder has.
fn needs_home(part: Part) -> bool {
    matches!(part, Part::Games | Part::Bios | Part::Saves | Part::Emulators)
}

/// Forget the files, folder games and ScummVM games listed under `dir`
/// (their matches and patches go with them).
fn forget_under(conn: &mut Connection, dir: &Path) -> Result<(), Error> {
    // As given, and with links resolved (as a scan may have stored it).
    let mut prefixes = vec![format!("{}/", dir.display())];
    if let Ok(real) = std::fs::canonicalize(dir) {
        prefixes.push(format!("{}/", real.display()));
    }
    let tx = conn.transaction()?;
    for t in ["files", "patch_files", "folder_games", "scummvm_ids"] {
        for prefix in &prefixes {
            tx.execute(
                &format!("DELETE FROM {t} WHERE substr(path, 1, length(?1)) = ?1"),
                params![prefix],
            )?;
        }
    }
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests;
