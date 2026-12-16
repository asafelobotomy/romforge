//! ScummVM's lists and MAME's own DAT.

use std::path::Path;

use crate::{Error, ImportedDat, Library, fetch, launch, layout, scummvm};

/// What [`Library::scummvm_import`] kept: entries in the list, ScummVM
/// games found in the scanned folders.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct ScummvmList {
    pub entries: usize,
    pub games: usize,
    /// Folders ScummVM's --detect named (including ones its list does).
    pub asked: usize,
    /// [`Library::scummvm_refresh`]: game ids libretro's `ScummVM.dat`
    /// named, or why it couldn't be had (ScummVM's own names stay then).
    pub titles: Option<usize>,
    pub titles_problem: Option<String>,
}

impl Library {
    /// Keep ScummVM's detection list (as `scummvm
    /// --dump-all-detection-entries` writes it) in the databases folder and
    /// name the ScummVM games in every scanned folder by it.
    pub fn scummvm_import(&mut self, list: &[u8]) -> Result<ScummvmList, Error> {
        let entries = scummvm::parse(&String::from_utf8_lossy(list))?.len();
        let dir = self
            .extdb_dir()
            .ok_or_else(|| Error::Settings("an in-memory library keeps no ScummVM list".into()))?;
        let path = dir.join(layout::SCUMMVM_LIST);
        crate::atomic::write(&path, list)?;
        let games = scummvm::refresh(&self.conn, Some(&path))?;
        Ok(ScummvmList {
            entries,
            games,
            ..ScummvmList::default()
        })
    }

    /// Import the installed MAME's own DAT (`mame -listxml`, made on this
    /// machine, never shipped) for the Arcade system; a newer MAME's
    /// replaces it.
    pub fn mame_dat(&mut self, env: &launch::Env) -> Result<ImportedDat, Error> {
        let (xml, version) = launch::mame_listxml(env)?;
        self.import_dat_bytes(
            &xml,
            &format!("mame -listxml ({version})"),
            Some(crate::systems::key!("Arcade")),
        )
    }

    /// Keep libretro's `ScummVM.dat` (its names for ScummVM game ids) in
    /// the databases folder, to title ScummVM games by. Returns how many
    /// game ids it names.
    pub fn scummvm_titles(&mut self, dat: &[u8]) -> Result<usize, Error> {
        let n = scummvm::titles(&String::from_utf8_lossy(dat))?.len();
        let dir = self
            .extdb_dir()
            .ok_or_else(|| Error::Settings("an in-memory library keeps no ScummVM titles".into()))?;
        crate::atomic::write(&dir.join(layout::SCUMMVM_TITLES), dat)?;
        let list = dir.join(layout::SCUMMVM_LIST);
        scummvm::refresh(&self.conn, Some(&list))?;
        Ok(n)
    }

    /// Download libretro's `ScummVM.dat` ([`Library::scummvm_titles`]).
    pub fn scummvm_titles_download(&mut self) -> Result<usize, Error> {
        let dat = fetch::get(&format!("{}/ScummVM.dat", fetch::LIBRETRO_DAT_BASE))?;
        self.scummvm_titles(&dat)
    }

    /// ScummVM's list brought up to date as a whole: libretro's names for
    /// its games first (its box art goes by them; a failure is said, not
    /// fatal), then the list from `list` (a saved
    /// `--dump-all-detection-entries`), else from the installed ScummVM.
    pub fn scummvm_refresh(&mut self, list: Option<&[u8]>) -> Result<ScummvmList, Error> {
        let titles = self.scummvm_titles_download();
        let mut r = match list {
            Some(bytes) => self.scummvm_import(bytes)?,
            None => {
                let env = self.env()?;
                self.scummvm_read(&env)?
            }
        };
        match titles {
            Ok(n) => r.titles = Some(n),
            Err(e) => r.titles_problem = Some(e.to_string()),
        }
        Ok(r)
    }

    /// Name a folder (or the zip or 7z a game is in) by hand as ScummVM's
    /// game `code` ("monkey", "kq5"), titled `title` or else libretro's name
    /// for the id. It is one ScummVM game from then on, identified by you
    /// (never detected), and the name follows its files. Returns the title.
    pub fn scummvm_name(&mut self, place: &Path, code: &str, title: Option<&str>) -> Result<String, Error> {
        let code = code.trim().to_ascii_lowercase();
        if code.is_empty()
            || !code
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_:".contains(&b))
        {
            return Err(Error::Search(format!(
                "{code:?} isn't a ScummVM game id (letters, digits, - and _)"
            )));
        }
        let place = std::fs::canonicalize(place)?;
        if !place.is_dir() && !scummvm::is_archive(&place) {
            return Err(Error::Search(format!(
                "{} is neither a folder nor a zip, 7z or RAR",
                place.display()
            )));
        }
        let names = self
            .extdb_dir()
            .map(|d| d.join(layout::SCUMMVM_TITLES))
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| scummvm::titles(&String::from_utf8_lossy(&b)).ok())
            .unwrap_or_default();
        let title = match title.map(str::trim).filter(|t| !t.is_empty()) {
            Some(t) => t.to_owned(),
            None => names.get(&code).cloned().unwrap_or_else(|| code.clone()),
        };
        scummvm::name_by_hand(&self.conn, &place, &code, &title)?;
        let list = self.extdb_dir().map(|d| d.join(layout::SCUMMVM_LIST));
        scummvm::refresh(&self.conn, list.as_deref())?;
        Ok(title)
    }

    /// Take back a name given with [`Library::scummvm_name`]; whether
    /// there was one.
    pub fn scummvm_forget(&mut self, place: &Path) -> Result<bool, Error> {
        let place = std::fs::canonicalize(place).unwrap_or_else(|_| place.to_owned());
        let had = scummvm::forget_by_hand(&self.conn, &place)?;
        if had {
            let list = self.extdb_dir().map(|d| d.join(layout::SCUMMVM_LIST));
            scummvm::refresh(&self.conn, list.as_deref())?;
        }
        Ok(had)
    }

    /// Ask the installed ScummVM for its detection list, then
    /// [`Library::scummvm_import`] it; then ask it what it finds in the
    /// scanned folders (`--detect`), for the engines its list leaves out.
    pub fn scummvm_read(&mut self, env: &launch::Env) -> Result<ScummvmList, Error> {
        let list = launch::scummvm_list(env)?;
        let mut r = self.scummvm_import(&list)?;
        let mut found = Vec::new();
        for root in scummvm::top_roots(&self.conn)? {
            found.extend(scummvm::parse_detect(&launch::scummvm_detect(env, &root)?, &root));
        }
        r.asked = scummvm::remember(&self.conn, &found)?;
        let list = self.extdb_dir().map(|d| d.join(layout::SCUMMVM_LIST));
        r.games = scummvm::refresh(&self.conn, list.as_deref())?;
        Ok(r)
    }

    /// Play on a ScummVM game still in its archive: whether a copy is
    /// unpacked in the cache already (Play then starts it at once).
    pub fn scummvm_cached(&self, row_id: &str) -> Result<bool, Error> {
        let v = self.cached_view()?;
        Ok(v.rows
            .iter()
            .find(|r| r.id == row_id && r.packed)
            .and_then(|r| r.folder.as_deref())
            .is_some_and(|f| crate::cleanup::cached_copy(Path::new(f)).is_some()))
    }

    /// Play's "Unpack to cache": the game's archive unpacked into
    /// romforge's cache, where Play starts it from; the archive stays.
    /// The copies Settings' "Unpack cache" says go are removed first.
    pub fn scummvm_unpack_cached(&self, row_id: &str) -> Result<std::path::PathBuf, Error> {
        let v = self.cached_view()?;
        let root = crate::cleanup::cache_root();
        crate::cleanup::sweep_cache_in(&root, self.settings()?.unpack_cache_keep())?;
        crate::cleanup::unpack_cached(&self.conn, &v, row_id, &root)
    }

    /// Play's "Unpack here": the game's archive unpacked into a folder
    /// beside it (journaled; the archive kept or trashed as Rename &
    /// Cleanup's setting says), then the library refreshed so the folder
    /// is the game.
    pub fn scummvm_unpack_here(
        &mut self,
        row_id: &str,
        cancel: &crate::job::Cancel,
    ) -> Result<crate::cleanup::CleanupReport, Error> {
        let plan = crate::cleanup::unpack_plan(&self.conn, row_id, self.home.as_ref())?;
        if plan.items.is_empty() {
            let why = plan
                .skipped
                .first()
                .map_or("it isn't a ScummVM game in an archive".to_owned(), |(t, w)| {
                    format!("{t}: {w}")
                });
            return Err(Error::Cleanup(why));
        }
        self.cleanup_apply_with(&plan, cancel, |_, _| {})
    }
}
