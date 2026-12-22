//! Forgetting files that no longer exist.

use std::collections::BTreeSet;
use std::path::Path;

use rusqlite::{Connection, params};

use crate::gone::{Looker, Place};
use crate::{Error, Library, identify, patcher, settings, view};

/// What the library stores of files that are gone.
#[derive(Default)]
struct Gone {
    files: BTreeSet<String>,
    games: Vec<String>,
    patches: Vec<String>,
    stamps: Vec<String>,
    checked: Vec<String>,
    art: Vec<String>,
    roots: Vec<String>,
}

impl Gone {
    /// Look every stored path up. Files on a drive that isn't connected
    /// stay out ([`Place::Away`]).
    fn find(conn: &Connection) -> Result<Gone, Error> {
        let mut looker = Looker::new();
        // `sql` gives each path and the folder it was scanned from (none:
        // the path's own folder).
        let mut gone = |sql: &str| -> Result<Vec<String>, Error> {
            let rows: Vec<(String, Option<String>)> = conn
                .prepare(sql)?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<Result<_, _>>()?;
            Ok(rows
                .into_iter()
                .filter(|(p, root)| {
                    // A patch in an archive: `archive.zip#member`.
                    let (path, _) = patcher::split_member(Path::new(p));
                    let within = root.as_deref().map(Path::new).or(path.parent());
                    looker.look(&path, within.unwrap_or(&path)) == Place::Gone
                })
                .map(|(p, _)| p)
                .collect())
        };
        Ok(Gone {
            files: gone(
                "SELECT DISTINCT f.path, s.path FROM files f JOIN scan_roots s ON s.root_id = f.root_id",
            )?
            .into_iter()
            .collect(),
            games: gone("SELECT path, NULL FROM folder_games")?,
            patches: gone(
                "SELECT p.path, s.path FROM patch_files p JOIN scan_roots s ON s.root_id = p.root_id",
            )?,
            stamps: gone(
                "SELECT t.path, s.path FROM scan_stamps t JOIN scan_roots s ON s.root_id = t.root_id",
            )?,
            checked: gone("SELECT path, NULL FROM av_checked")?,
            art: gone("SELECT DISTINCT path, NULL FROM art WHERE path IS NOT NULL")?,
            roots: gone("SELECT path, NULL FROM scan_roots")?,
        })
    }
}

impl Library {
    /// Forget what the library stores of files that no longer exist
    /// (deleted, moved or renamed outside romforge), in every folder ever
    /// scanned: Refresh rescans only the folders Settings names. Files on a
    /// drive that isn't connected are kept. A game's details, pictures and
    /// the title you gave it stay for when its file is found again. Returns
    /// how many files, patches and folder games were forgotten.
    pub fn forget_gone(&mut self) -> Result<usize, Error> {
        // Looked up before the write lock is taken: a slow drive holds
        // nobody up.
        let gone = Gone::find(&self.conn)?;
        let s = settings::load(&self.conn)?;
        let kept: Vec<_> = [s.source_dir, s.library_dir, self.home.as_ref().map(|h| h.games())]
            .into_iter()
            .flatten()
            .collect();
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        for (sql, paths) in [
            ("DELETE FROM folder_games WHERE path = ?1", &gone.games),
            ("DELETE FROM patch_files WHERE path = ?1", &gone.patches),
            ("DELETE FROM scan_stamps WHERE path = ?1", &gone.stamps),
            ("DELETE FROM av_checked WHERE path = ?1", &gone.checked),
            // Not looked for since: Enrich fetches the picture again.
            (
                "UPDATE art SET path = NULL, checked_at = '' WHERE path = ?1",
                &gone.art,
            ),
        ] {
            let mut stmt = tx.prepare(sql)?;
            for p in paths {
                stmt.execute([p])?;
            }
        }
        {
            let mut stmt = tx.prepare("DELETE FROM files WHERE path = ?1")?;
            for p in &gone.files {
                stmt.execute([p])?;
            }
            // The folders Settings names keep the scope they were scanned with.
            let mut stmt = tx.prepare(
                "DELETE FROM scan_roots WHERE path = ?1
                   AND NOT EXISTS (SELECT 1 FROM files f WHERE f.root_id = scan_roots.root_id)
                   AND NOT EXISTS (SELECT 1 FROM patch_files p WHERE p.root_id = scan_roots.root_id)",
            )?;
            for p in gone
                .roots
                .iter()
                .filter(|p| !kept.iter().any(|k| k == Path::new(p)))
            {
                stmt.execute([p])?;
            }
        }
        // A copy that was a duplicate of a forgotten file is the game now.
        if !gone.files.is_empty() {
            identify::identify(&tx, identify::Relook::Nothing)?;
        }
        if !gone.files.is_empty() || !gone.patches.is_empty() {
            patcher::refresh(&tx)?;
        }
        tx.commit()?;
        Ok(gone.files.len() + gone.games.len() + gone.patches.len())
    }

    /// Take out of `d` what is no longer on disk since the last scan:
    /// `d.gone` counts those files, `d.away` says some are only out of reach.
    pub(super) fn without_gone(&self, d: &mut view::GameDetail) -> Result<(), Error> {
        let mut looker = Looker::new();
        let mut place = self.conn.prepare_cached(
            "SELECT f.path, s.path FROM files f JOIN scan_roots s ON s.root_id = f.root_id WHERE f.file_id = ?1",
        )?;
        let ids = d.row.file_ids().to_vec();
        let mut files = Vec::with_capacity(d.files.len());
        for (id, f) in ids.into_iter().zip(std::mem::take(&mut d.files)) {
            let (path, root): (String, String) =
                place.query_row(params![id], |r| Ok((r.get(0)?, r.get(1)?)))?;
            match looker.look(Path::new(&path), Path::new(&root)) {
                Place::Gone => {
                    d.gone += 1;
                    d.row.files = d.row.files.saturating_sub(1);
                    d.row.size = d.row.size.saturating_sub(f.size);
                    continue;
                }
                Place::Away => d.away = true,
                Place::Here => {}
            }
            files.push(f);
        }
        d.files = files;
        if let Some(folder) = d.row.folder.clone() {
            let folder = Path::new(&folder);
            match looker.look(folder, folder.parent().unwrap_or(folder)) {
                Place::Gone => {
                    d.gone += 1;
                    d.row.folder = None;
                }
                Place::Away => d.away = true,
                Place::Here => {}
            }
        }
        let patches = d.patches.len();
        d.patches.retain(|p| {
            let (path, _) = patcher::split_member(&p.path);
            looker.look(&path, path.parent().unwrap_or(&path)) != Place::Gone
        });
        d.gone += patches - d.patches.len();
        d.art.retain(|_, p| Path::new(p).exists());
        d.art_sources.retain(|k, _| d.art.contains_key(k));
        Ok(())
    }
}
