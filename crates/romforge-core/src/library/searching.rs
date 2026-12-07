//! The search queue and naming games by hand. Each works on the list the
//! app shows ([`Library::library_view`], built once and kept), so any of its
//! row ids may be given.

use std::path::Path;

use crate::{Error, Library, enrich, search, view, wikidata};

impl Library {
    /// Games and files that need the owner (milestone 8).
    pub fn search_queue(&self, only: Option<&[String]>) -> Result<Vec<search::QueueItem>, Error> {
        search::queue(
            &self.conn,
            &*self.cached_view()?,
            only,
            self.extdb_dir().as_deref(),
        )
    }

    /// Search one scraper for a row (the Search dialog's results table).
    /// `api`: Wikidata's entity search ([`search::WIKIDATA_API`]).
    pub fn search_find(
        &self,
        row_id: &str,
        scraper: search::Scraper,
        text: Option<&str>,
        system: Option<&str>,
        api: &str,
    ) -> Result<Vec<search::Found>, Error> {
        search::find(
            &self.conn,
            &*self.cached_view()?,
            row_id,
            scraper,
            text,
            system,
            api,
            self.extdb_dir().as_deref(),
        )
    }

    /// The preview pane for a result: details, DAT ROMs against your file,
    /// box art.
    pub fn search_preview(
        &self,
        row_id: &str,
        found: &search::Found,
        cache_dir: &Path,
        thumbnails_base: &str,
    ) -> Result<search::Preview, Error> {
        search::preview(
            &self.conn,
            &*self.cached_view()?,
            row_id,
            found,
            cache_dir,
            thumbnails_base,
        )
    }

    /// Name or settle a Search result for a row (no art fetch). The list is
    /// rebuilt so the new row id is known; Enrich can follow with
    /// [`Library::enrich_rows`].
    pub fn search_apply(
        &mut self,
        row_id: &str,
        found: &search::Found,
        system: Option<&str>,
    ) -> Result<search::Chosen, Error> {
        let v = self.cached_view()?;
        let taken = search::apply(
            &mut self.conn,
            &v,
            row_id,
            found,
            system,
            Some(crate::wikidata::ENDPOINT),
        )?;
        let v = self.cached_view()?;
        Ok(search::Chosen {
            row_id: search::row_in(&v, &taken.system, &taken.title)?,
            enrich: taken.enrich,
        })
    }

    /// Take a result for a row, then fetch for that game what `opts` asks.
    pub fn search_choose(
        &mut self,
        row_id: &str,
        found: &search::Found,
        system: Option<&str>,
        opts: &enrich::EnrichOptions,
    ) -> Result<search::Chosen, Error> {
        let opts = self.with_extdb(opts);
        let v = self.cached_view()?;
        let taken = search::choose(&mut self.conn, &v, row_id, found, system, &opts)?;
        // The list built again once, and kept for the app's next look.
        let v = self.cached_view()?;
        Ok(search::Chosen {
            row_id: search::row_in(&v, &taken.system, &taken.title)?,
            enrich: taken.enrich,
        })
    }

    /// Name each row by its strongest suggestion, when that is a name
    /// match or better ([`search::accept`]).
    pub fn search_accept(&mut self, ids: &[String]) -> Result<Vec<search::Accepted>, Error> {
        self.search_accept_with(ids, &crate::job::Cancel::default(), |_, _| {})
    }

    /// [`Library::search_accept`] that can be stopped between rows, with
    /// `progress(done, total)`.
    pub fn search_accept_with(
        &mut self,
        ids: &[String],
        cancel: &crate::job::Cancel,
        progress: impl FnMut(usize, usize),
    ) -> Result<Vec<search::Accepted>, Error> {
        let v = self.cached_view()?;
        let dbs = self.extdb_dir();
        search::accept(&mut self.conn, &v, ids, dbs.as_deref(), cancel, progress)
    }

    /// Search's Auto-identify: name `ids` (every row no hash identified,
    /// when `None`) by their suggestions where they are sure
    /// ([`crate::suggest::sure`]); never verified. Can be stopped between
    /// rows, with `progress(done, total)`.
    pub fn search_auto_with(
        &mut self,
        ids: Option<&[String]>,
        cancel: &crate::job::Cancel,
        progress: impl FnMut(usize, usize),
    ) -> Result<Vec<search::Accepted>, Error> {
        let v = self.cached_view()?;
        let dbs = self.extdb_dir();
        search::auto(&mut self.conn, &v, ids, dbs.as_deref(), cancel, progress)
    }

    /// Auto-identify after a scan, when Settings' `auto_identify` is on:
    /// how many rows it named (0 when off).
    pub fn auto_identify_after_scan(&mut self, cancel: &crate::job::Cancel) -> Result<usize, Error> {
        if !crate::settings::load(&self.conn)?.auto_identify {
            return Ok(0);
        }
        let named = self.search_auto_with(None, cancel, |_, _| {})?;
        Ok(named.iter().filter(|a| a.named.is_some()).count())
    }

    /// Name a row's files yourself ("identified by you").
    pub fn identify_as(&mut self, row_id: &str, system: &str, title: &str) -> Result<(), Error> {
        let v = self.cached_view()?;
        search::identify(&mut self.conn, &v, row_id, system, title, None)
    }

    /// Name a row's files as a translation or hack of a DAT game, listed
    /// under [`view::Derived::title`] ("translation of X", never verified).
    pub fn identify_derived(
        &mut self,
        row_id: &str,
        system: &str,
        derived: &view::Derived,
    ) -> Result<(), Error> {
        let v = self.cached_view()?;
        search::identify(
            &mut self.conn,
            &v,
            row_id,
            system,
            &derived.title(),
            Some(derived),
        )
    }

    pub fn forget_identity(&mut self, row_id: &str) -> Result<(), Error> {
        let v = self.cached_view()?;
        // A ScummVM folder you named: the name goes, its files come back.
        if let Some(r) = v.rows.iter().find(|r| r.id == row_id && r.id.starts_with("d:"))
            && r.status == view::RowStatus::ByYou
            && let Some(place) = r.folder.clone()
        {
            self.scummvm_forget(Path::new(&place))?;
            return Ok(());
        }
        search::forget(&mut self.conn, &v, row_id)
    }

    pub fn wikidata_candidates(&self, row_id: &str) -> Result<Vec<wikidata::Candidate>, Error> {
        search::wikidata_candidates(&self.conn, &*self.cached_view()?, row_id)
    }

    pub fn settle_wikidata(&mut self, endpoint: &str, row_id: &str, qid: &str) -> Result<(), Error> {
        let v = self.cached_view()?;
        search::settle_wikidata(&mut self.conn, &v, endpoint, row_id, qid)
    }
}
