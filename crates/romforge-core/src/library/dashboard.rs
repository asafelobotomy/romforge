//! The Dashboard's numbers ([`crate::dashboard`]), gathered from the
//! library, the BIOS check, the Saves page, the folders on disk and
//! Convert's plan. Only reads.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::dashboard::{self, Dashboard, Folder, Storage};
use crate::settings::{key, row};
use crate::view::RowStatus;
use crate::{Error, Library, news};

impl Library {
    pub fn dashboard(&self) -> Result<Dashboard, Error> {
        let overview = self.overview()?;
        let bios = self
            .firmware_report()
            .ok()
            .map(|r| dashboard::bios_split(&overview.platforms, &r));
        let saves = dashboard::saves_total(&self.saves_page().unwrap_or_default());
        let convert = self.convert_plan(None).ok().map(|p| dashboard::conversions(&p));
        let view = self.cached_view()?;
        let mut by_platform: BTreeMap<&str, u64> = BTreeMap::new();
        for r in &view.rows {
            let counted = !r.unmatched
                && !matches!(
                    r.status,
                    RowStatus::Firmware | RowStatus::Patch | RowStatus::Missing
                );
            if let Some(s) = r.system.as_deref().filter(|_| counted) {
                *by_platform.entry(s).or_default() += r.size;
            }
        }
        let mut platform_bytes: Vec<(String, u64)> =
            by_platform.into_iter().map(|(k, b)| (k.to_owned(), b)).collect();
        platform_bytes.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        Ok(Dashboard {
            storage: self.storage()?,
            overview,
            bios,
            saves,
            convert,
            platform_bytes,
        })
    }

    /// What the scanned files and the RomForge folder take on disk.
    fn storage(&self) -> Result<Storage, Error> {
        let (scanned_files, scanned_bytes): (i64, i64) =
            self.conn
                .query_row("SELECT count(*), coalesce(sum(size), 0) FROM files", [], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })?;
        let mut places: Vec<(&'static str, Vec<PathBuf>)> = Vec::new();
        if let Some(h) = &self.home {
            places.extend([
                ("games", vec![h.games()]),
                ("media", vec![h.media()]),
                ("saves", vec![h.saves(), h.states()]),
                ("bios", vec![h.bios()]),
                ("screenshots", vec![h.screenshots()]),
                ("emulators", vec![h.emulators()]),
                ("databases", vec![h.databases()]),
                ("trash", vec![h.trash()]),
            ]);
        }
        places.push(("cache", vec![crate::enrich::default_cache_dir()]));
        let mut folders: Vec<Folder> = places
            .into_iter()
            .map(|(key, dirs)| {
                let (files, bytes) = dirs
                    .iter()
                    .map(|d| crate::du::files_under(d))
                    .fold((0, 0), |(n, b), (n2, b2)| (n + n2, b + b2));
                Folder {
                    key,
                    path: dirs[0].display().to_string(),
                    files,
                    bytes,
                }
            })
            .collect();
        folders.sort_by_key(|f| std::cmp::Reverse(f.bytes));
        let drive = self
            .home
            .as_ref()
            .map(|h| h.root().to_path_buf())
            .or_else(|| self.settings().ok()?.library_dir);
        Ok(Storage {
            scanned_files,
            scanned_bytes: u64::try_from(scanned_bytes).unwrap_or(0),
            folders,
            drive_free: drive.as_deref().and_then(crate::du::free_at),
            drive_size: drive.as_deref().and_then(crate::du::drive_size),
        })
    }

    /// The Dashboard's cards and banner ([`crate::dashboard::layout`]).
    pub fn dashboard_layout(&self) -> Result<crate::dashboard::layout::Layout, Error> {
        Ok(crate::dashboard::layout::load(&self.conn)?)
    }

    /// Keep the Dashboard's layout; returns what was kept (cleaned).
    pub fn set_dashboard_layout(
        &self,
        l: &crate::dashboard::layout::Layout,
    ) -> Result<crate::dashboard::layout::Layout, Error> {
        Ok(crate::dashboard::layout::save(&self.conn, l)?)
    }

    /// The news feeds turned on ([`key::NEWS_FEEDS`]).
    pub fn news_feeds(&self) -> Result<Vec<&'static news::Feed>, Error> {
        Ok(news::chosen(row::get(&self.conn, key::NEWS_FEEDS)?.as_deref()))
    }

    /// Turn on exactly the feeds `ids` (unknown ids are dropped); none
    /// turns the news off.
    pub fn set_news_feeds(&self, ids: &[String]) -> Result<Vec<&'static news::Feed>, Error> {
        let on: Vec<&str> = news::FEEDS
            .iter()
            .filter(|f| ids.iter().any(|i| i == f.id))
            .map(|f| f.id)
            .collect();
        row::set(&self.conn, key::NEWS_FEEDS, &on.join(","))?;
        self.news_feeds()
    }
}
