//! A game's own guides, by library row, and RetroAchievements' guides.

use std::path::Path;

use crate::cheevos::guides as ra;
use crate::cheevos::{ForGame, game_view};
use crate::guide::{self, wikibooks};
use crate::job::{Cancel, Step};
use crate::{Error, Library};

impl Library {
    pub fn guides(&self, row_id: &str) -> Result<Vec<guide::Guide>, Error> {
        let (system, title) = self.guide_game(row_id)?;
        guide::guides(&self.conn, &system, &title)
    }

    /// Keep a copy of the user's file as a guide of the game.
    pub fn add_guide(&mut self, row_id: &str, file: &Path) -> Result<guide::Guide, Error> {
        let (system, title) = self.guide_game(row_id)?;
        guide::add(&self.conn, &self.manual_media(), &system, &title, file)
    }

    /// The guides Wikibooks has for the game, that it doesn't have yet.
    pub fn guide_offers(&self, row_id: &str) -> Result<Vec<wikibooks::Offer>, Error> {
        let (system, title) = self.guide_game(row_id)?;
        let have = guide::guides(&self.conn, &system, &title)?;
        let mut offers = wikibooks::offers(&system, &title);
        offers.retain(|o| have.iter().all(|g| g.name != wikibooks::name(&o.book)));
        Ok(offers)
    }

    /// Download a book of [`Self::guide_offers`] as a guide of the game.
    pub fn download_guide(
        &mut self,
        row_id: &str,
        book: &str,
        cancel: &Cancel,
        step: &mut dyn FnMut(Step),
    ) -> Result<guide::Guide, Error> {
        let (system, title) = self.guide_game(row_id)?;
        let to = wikibooks::To {
            media: &self.manual_media(),
            staging: &self.manual_staging()?,
            scan: crate::settings::load(&self.conn)?.scan_downloads,
        };
        wikibooks::download(&self.conn, &to, (&system, &title), book, cancel, step)
    }

    pub fn remove_guide(&mut self, id: i64) -> Result<(), Error> {
        guide::remove(&self.conn, &self.manual_media(), id)
    }

    pub fn set_guide_place(&mut self, id: i64, place: f64) -> Result<(), Error> {
        guide::set_place(&self.conn, id, place)
    }

    /// The game's Achievements tab, from what is kept.
    pub fn cheevos_for_game(&self, row_id: &str) -> Result<ForGame, Error> {
        let (system, title) = self.guide_game(row_id)?;
        game_view::for_game(&self.conn, row_id, &system, &title)
    }

    /// Ask RetroAchievements' wiki which games have guides, when that
    /// wasn't asked this week (or `force`). Returns whether it was.
    pub fn cheevos_refresh_guides(&self, force: bool, cancel: &Cancel) -> Result<bool, Error> {
        ra::refresh(&self.conn, force, cancel)
    }

    /// A page of RetroAchievements' guides wiki, fetched or kept.
    pub fn cheevos_guide_page(&self, page: &str, fresh: bool) -> Result<ra::Page, Error> {
        ra::page(&crate::enrich::default_cache_dir(), page, fresh)
    }

    /// Keep a guide and its `pictures` for reading offline.
    pub fn cheevos_save_guide(
        &self,
        page: &str,
        pictures: &[String],
        cancel: &Cancel,
        step: &mut dyn FnMut(Step),
    ) -> Result<ra::Saved, Error> {
        let scan = crate::settings::load(&self.conn)?.scan_downloads;
        let cache = crate::enrich::default_cache_dir();
        ra::save(&cache, page, pictures, scan, cancel, step)
    }
}
