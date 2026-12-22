//! The owner's folders and how cleanup & rename treats them.
//!
//! - **Source**: where unprocessed ROMs land. Refresh scans it.
//! - **Library** (optional): where cleanup & rename (milestone 10) puts
//!   processed games, sorted by system; Refresh scans it too and Play uses
//!   what is there.
//! - **Keep originals**: cleanup works on copies in the **staging** folder
//!   and leaves the Source files where they are; without it the originals
//!   go to the trash once the processed file is verified (house rule 7).
//! - **Staging**: scratch space for cleanup, `<cache>/staging` by default.
//! - **Keys**: optional credentials for ScreenScraper, SteamGridDB and IGDB
//!   (house rule 10). Kept in the local database, shown masked.
//!
//! Stored in the database, so the CLI and the app share them.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, params};

use crate::Error;

pub mod key;
mod keys;
pub use keys::*;
pub(crate) mod row;
mod store;
pub use store::*;
mod language;
pub use language::LANGUAGES;
mod regions;
pub use regions::parse_regions;
mod details;
pub use details::{
    Choice, DetailsInfo, FS_DETAILS, clean_fs_details, default_fs_details, fs_details_info, save_fs_details,
};
mod bookshelf;
mod defaults;
pub use bookshelf::{
    Bookshelf, BookshelfInfo, SHELF_DETAILS, SHELF_DIRECTIONS, SHELF_GROUPS, SHELF_MAX, SHELF_MAX_BESIDE,
    SHELF_SORTS, bookshelf_info, save_bookshelf,
};
pub use defaults::{
    ATTRACT_MINUTES, SCAN_IMPORTS, SCREENSAVER_MINUTES, UNPACK_CACHE, WHILE_PLAYING, arcade_choices,
};
use defaults::{
    default_list_age, default_scan_imports, default_true, default_unpack_cache, default_volume,
    default_while_playing, list,
};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Settings {
    pub source_dir: Option<PathBuf>,
    pub library_dir: Option<PathBuf>,
    pub keep_originals: bool,
    /// Rename & Cleanup's "Replace originals": each game is renamed and
    /// repacked in its own folder (not moved into RomForge or the Library),
    /// its original to the trash. Never with `keep_originals`.
    #[serde(default)]
    pub in_place: bool,
    /// `None` means [`default_staging_dir`].
    pub staging_dir: Option<PathBuf>,
    /// BIOS files imported into the RomForge folder's `Bios/` (dropped, or
    /// found on this computer) stay where they were too (on, the default);
    /// off, each original goes to the trash once its copy is checked.
    #[serde(default = "default_true")]
    pub bios_leave_in_place: bool,
    /// Optional credentials for online sources (house rule 10, tiers 2 and
    /// 3). Stored in the local database; never shown in full.
    #[serde(default)]
    pub keys: Keys,
    /// Details shows a box for every kind of art, even ones with nothing
    /// in them (off: only the art there is).
    #[serde(default)]
    pub show_empty_media: bool,
    /// Version rows show region and language as flag emojis (on, the
    /// default) or as text ("USA", "En").
    #[serde(default = "default_true")]
    pub region_flags: bool,
    /// Look at each emulator and core romforge downloads with oysterAV
    /// before it is put in place, and refuse one with a threat in it (or
    /// that could not be checked). Off by default.
    #[serde(default)]
    pub scan_downloads: bool,
    /// What a scan or a BIOS import does with a file the antivirus
    /// (oysterAV, else ClamAV) flags the first time it sees it: `block`
    /// (the default: kept out until you choose), `warn` or `off`.
    #[serde(default = "default_scan_imports")]
    pub scan_imports: String,
    /// List every DAT version of a game romforge can link, even ones you
    /// don't have (off by default: only what you own, plus a missing
    /// original when you only have a translation, hack or patch).
    #[serde(default)]
    pub show_missing_versions: bool,
    /// Scan folder and Refresh end with Auto-identify (only the sure
    /// suggestions, never verified). Off by default.
    #[serde(default)]
    pub auto_identify: bool,
    /// The arcade system (its key) Import puts a set in when several
    /// arcade systems' DATs verify it; empty: the systems table's order
    /// ([`Settings::arcade_order`]).
    #[serde(default)]
    pub arcade_first: String,
    /// Which region's version is a game's main row in the library, best
    /// first ("USA", "Europe", "Japan"...). Empty: [`crate::organize::DEFAULT_REGIONS`].
    #[serde(default)]
    pub regions: Vec<String>,
    /// The language descriptions are fetched in ([`LANGUAGES`]); empty:
    /// the system's ([`Settings::language`]).
    #[serde(default)]
    pub language: String,
    /// Enrich downloads video snaps (short MP4 gameplay clips, 2–30 MB
    /// each); off by default.
    #[serde(default)]
    pub video_snaps: bool,
    /// The sidebar's platform icons ([`crate::enrich::PLATFORM_ICON_THEMES`]:
    /// controllers, consoles or logos), or "none" for plain badges. Empty:
    /// "logo", the platforms' own logos.
    #[serde(default)]
    pub platform_icons: String,
    /// Threads for long jobs (hashing, repacking, downloads from several
    /// hosts): 0 picks one per CPU, at most 8 ([`crate::parallel::threads`]);
    /// 1 suits a slow spinning disk.
    #[serde(default)]
    pub threads: usize,
    /// Refresh downloads a system's online lists again (DATs, serials,
    /// clone lists) once they are this many days old; 0: Refresh never
    /// goes online for them.
    #[serde(default = "default_list_age")]
    pub list_age_days: u32,
    /// Copies kept of each save folder that lives outside `Saves/`.
    #[serde(default = "crate::saves::backup::default_keep")]
    pub save_copies: u32,
    /// What romforge's window does while a game plays: "tray" (hidden,
    /// a tray icon brings it back; the default), "minimise" or "stay".
    /// It comes back by itself when the game ends.
    #[serde(default = "default_while_playing")]
    pub while_playing: String,
    /// The app opens in its fullscreen mode (pad and TV sized) rather than
    /// the desktop library.
    #[serde(default)]
    pub start_fullscreen: bool,
    /// The fullscreen mode's attract mode after this many minutes idle
    /// (games shown in turn); 0: never (the default).
    #[serde(default)]
    pub attract_minutes: u32,
    /// The attract mode dims to a screensaver after this many more
    /// minutes; 0: never.
    #[serde(default)]
    pub screensaver_minutes: u32,
    /// Music the fullscreen mode plays (a folder of the user's own; none:
    /// no music). Paused while a game runs.
    #[serde(default)]
    pub music_dir: Option<PathBuf>,
    /// 0 to 100.
    #[serde(default = "default_volume")]
    pub music_volume: u32,
    #[serde(default = "default_true")]
    pub music_shuffle: bool,
    /// The details the fullscreen mode shows of the game in focus (of
    /// [`FS_DETAILS`]); the rest are turned off.
    #[serde(default = "default_fs_details")]
    pub fs_details: Vec<String>,
    /// How the fullscreen bookshelf stands the games ([`Bookshelf`]).
    #[serde(default)]
    pub fs_bookshelf: Bookshelf,
    /// Play's "Unpack to cache" copies ([`UNPACK_CACHE`]): "auto" (the
    /// default) removes those nothing plays again, "keep" none, "days"
    /// also those unplayed for `unpack_cache_days`.
    #[serde(default = "default_unpack_cache")]
    pub unpack_cache: String,
    #[serde(default = "default_list_age")]
    pub unpack_cache_days: u32,
}

impl Settings {
    /// The icon theme to use, or `None` for none.
    pub fn icon_theme(&self) -> Option<&str> {
        match self.platform_icons.as_str() {
            "" => Some("logo"),
            "none" => None,
            t => Some(t),
        }
    }
}

/// `<cache>/staging`, the cleanup scratch folder unless one is set.
pub fn default_staging_dir() -> PathBuf {
    crate::enrich::default_cache_dir().join("staging")
}

impl Settings {
    /// [`Settings::regions`], or the default order when none is set.
    pub fn region_order(&self) -> Vec<String> {
        if self.regions.is_empty() {
            crate::organize::DEFAULT_REGIONS
                .iter()
                .map(|r| (*r).to_owned())
                .collect()
        } else {
            self.regions.clone()
        }
    }

    /// The arcade systems' keys, [`Settings::arcade_first`] first, then
    /// the systems table's order.
    pub fn arcade_order(&self) -> Vec<&'static str> {
        let mut keys: Vec<&'static str> = arcade_choices().into_iter().map(|(k, _)| k).collect();
        keys.sort_by_key(|k| *k != self.arcade_first);
        keys
    }

    pub fn staging(&self) -> PathBuf {
        self.staging_dir.clone().unwrap_or_else(default_staging_dir)
    }

    /// Check the folders make sense together, and make them absolute.
    /// Source and Library must exist and must not contain one another (a
    /// Refresh of one would otherwise pick up the other's files twice, and
    /// cleanup could feed on its own output). Staging may not exist yet but
    /// must stay outside both.
    pub fn validated(&self) -> Result<Settings, Error> {
        self.validated_beside(None)
    }

    /// [`Settings::validated`], with what is `stored` now: a Source or
    /// Library kept as it was may be away (its drive unplugged), so the
    /// other settings can still be saved meanwhile.
    pub(crate) fn validated_beside(&self, stored: Option<&Settings>) -> Result<Settings, Error> {
        let bad = |m: String| Err(Error::Settings(m));
        type Dir = Option<PathBuf>;
        let existing = |label: &str, p: &Dir, was: Option<&Dir>| -> Result<Dir, Error> {
            match p {
                None => Ok(None),
                Some(p) if p.as_os_str().is_empty() => Ok(None),
                Some(p) if was.is_some_and(|w| w.as_ref() == Some(p)) && !p.exists() => Ok(Some(p.clone())),
                Some(p) => {
                    let c = std::fs::canonicalize(p)
                        .map_err(|e| Error::Settings(format!("{label} folder {}: {e}", p.display())))?;
                    if !c.is_dir() {
                        return Err(Error::Settings(format!(
                            "{label} {} is not a folder",
                            c.display()
                        )));
                    }
                    Ok(Some(c))
                }
            }
        };
        let source = existing("Source", &self.source_dir, stored.map(|s| &s.source_dir))?;
        let library = existing("Library", &self.library_dir, stored.map(|s| &s.library_dir))?;
        let staging = match &self.staging_dir {
            Some(p) if !p.as_os_str().is_empty() => {
                Some(std::fs::canonicalize(p).or_else(|_| std::path::absolute(p))?)
            }
            _ => None,
        };
        let overlap = |a: &Path, b: &Path| a.starts_with(b) || b.starts_with(a);
        if let (Some(s), Some(l)) = (&source, &library)
            && overlap(s, l)
        {
            return bad("Source and Library can't be the same folder or inside one another".into());
        }
        let stage = staging.clone().unwrap_or_else(default_staging_dir);
        for (label, dir) in [("Source", &source), ("Library", &library)] {
            if let Some(d) = dir
                && overlap(&stage, d)
            {
                return bad(format!(
                    "the staging folder can't be inside {label}, or contain it"
                ));
            }
        }
        if self.in_place && self.keep_originals {
            return bad("Replace originals puts the originals in the trash; it can't keep them".into());
        }
        if self.keep_originals && library.is_none() {
            return bad("Keep originals needs a Library folder for the processed copies".into());
        }
        let keys = self.keys.trimmed();
        let pair = |a: &Option<String>, b: &Option<String>, what: &str| {
            if a.is_some() != b.is_some() {
                Err(Error::Settings(format!("{what} needs both fields")))
            } else {
                Ok(())
            }
        };
        pair(
            &keys.screenscraper_dev_id,
            &keys.screenscraper_dev_password,
            "ScreenScraper developer login",
        )?;
        pair(
            &keys.screenscraper_user,
            &keys.screenscraper_password,
            "ScreenScraper user login",
        )?;
        pair(
            &keys.igdb_client_id,
            &keys.igdb_client_secret,
            "IGDB (Twitch client ID and secret)",
        )?;
        Ok(Settings {
            source_dir: source,
            library_dir: library,
            keep_originals: self.keep_originals,
            in_place: self.in_place,
            staging_dir: staging,
            bios_leave_in_place: self.bios_leave_in_place,
            keys,
            show_empty_media: self.show_empty_media,
            region_flags: self.region_flags,
            scan_downloads: self.scan_downloads,
            scan_imports: match self.scan_imports.trim() {
                "" => default_scan_imports(),
                w if SCAN_IMPORTS.contains(&w) => w.to_owned(),
                w => return bad(format!("no malware choice {w:?} (block, warn or off)")),
            },
            show_missing_versions: self.show_missing_versions,
            auto_identify: self.auto_identify,
            // The first is the default: stored as none.
            arcade_first: match self.arcade_first.trim() {
                k if k.is_empty() || arcade_choices().first().is_some_and(|(a, _)| *a == k) => String::new(),
                k if arcade_choices().iter().any(|(a, _)| *a == k) => k.to_owned(),
                k => return bad(format!("{k:?} is not an arcade system")),
            },
            threads: match self.threads {
                0..=64 => self.threads,
                n => return bad(format!("{n} threads is too many (0 for automatic, at most 64)")),
            },
            start_fullscreen: self.start_fullscreen,
            attract_minutes: match self.attract_minutes {
                n if ATTRACT_MINUTES.contains(&n) => n,
                n => {
                    return bad(format!(
                        "attract mode after {n} minutes: one of {}",
                        list(ATTRACT_MINUTES)
                    ));
                }
            },
            screensaver_minutes: match self.screensaver_minutes {
                n if SCREENSAVER_MINUTES.contains(&n) => n,
                n => {
                    return bad(format!(
                        "screensaver after {n} minutes: one of {}",
                        list(SCREENSAVER_MINUTES)
                    ));
                }
            },
            music_dir: match &self.music_dir {
                Some(p) if p.as_os_str().is_empty() => None,
                Some(p) if !p.is_dir() => {
                    return bad(format!("the music folder {} isn't there", p.display()));
                }
                Some(p) => Some(p.canonicalize().unwrap_or_else(|_| p.clone())),
                None => None,
            },
            music_volume: self.music_volume.min(100),
            music_shuffle: self.music_shuffle,
            fs_details: clean_fs_details(&self.fs_details),
            fs_bookshelf: self.fs_bookshelf.cleaned(),
            while_playing: match self.while_playing.trim() {
                "" => default_while_playing(),
                w if WHILE_PLAYING.contains(&w) => w.to_owned(),
                w => {
                    return bad(format!(
                        "no window choice {w:?} while playing (tray, minimise or stay)"
                    ));
                }
            },
            list_age_days: match self.list_age_days {
                0..=3650 => self.list_age_days,
                n => return bad(format!("{n} days is too long (0 for never, at most 3650)")),
            },
            save_copies: match self.save_copies {
                1..=crate::saves::backup::MOST_KEPT => self.save_copies,
                n => return bad(format!("{n} copies of a save: from 1 to 50")),
            },
            platform_icons: {
                let t = self.platform_icons.trim();
                if !t.is_empty() && t != "none" && !crate::enrich::PLATFORM_ICON_THEMES.contains(&t) {
                    return bad(format!("no platform icon theme {t:?}"));
                }
                t.to_owned()
            },
            language: language::cleaned(&self.language).map_err(Error::Settings)?,
            video_snaps: self.video_snaps,
            unpack_cache: defaults::unpack_cache(&self.unpack_cache, self.unpack_cache_days)?,
            unpack_cache_days: self.unpack_cache_days,
            regions: self
                .regions
                .iter()
                .map(|r| r.trim().to_owned())
                .filter(|r| !r.is_empty())
                .collect(),
        })
    }
}

#[cfg(test)]
mod tests;
