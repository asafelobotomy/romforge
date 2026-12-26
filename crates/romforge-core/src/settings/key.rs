//! Every key of the `settings` table, in one place: the owner's settings
//! (what [`super::load`] reads and Reset romforge wipes) and romforge's own
//! bookkeeping rows. A key is spelt here once and named everywhere else.

/// Declares the owner's settings and [`OWNER`], the list of them, from one
/// list, so a new setting can't be left out of Reset.
macro_rules! owner_keys {
    ($($(#[$m:meta])* $name:ident = $value:literal,)*) => {
        $($(#[$m])* pub const $name: &str = $value;)*
        /// Every owner's setting above: the rows Reset romforge's
        /// "Settings" wipes.
        pub const OWNER: &[&str] = &[$($name),*];
    };
}

owner_keys! {
    SOURCE_DIR = "source_dir",
    LIBRARY_DIR = "library_dir",
    KEEP_ORIGINALS = "keep_originals",
    IN_PLACE = "in_place",
    STAGING_DIR = "staging_dir",
    BIOS_LEAVE_IN_PLACE = "bios_leave_in_place",
    SCREENSCRAPER_DEV_ID = "screenscraper_dev_id",
    SCREENSCRAPER_DEV_PASSWORD = "screenscraper_dev_password",
    SCREENSCRAPER_USER = "screenscraper_user",
    SCREENSCRAPER_PASSWORD = "screenscraper_password",
    STEAMGRIDDB_KEY = "steamgriddb_key",
    IGDB_CLIENT_ID = "igdb_client_id",
    IGDB_CLIENT_SECRET = "igdb_client_secret",
    SHOW_EMPTY_MEDIA = "show_empty_media",
    VIDEO_SNAPS = "video_snaps",
    REGION_FLAGS = "region_flags",
    SCAN_DOWNLOADS = "scan_downloads",
    SCAN_IMPORTS = "scan_imports",
    SHOW_MISSING_VERSIONS = "show_missing_versions",
    AUTO_IDENTIFY = "auto_identify",
    ARCADE_FIRST = "arcade_first",
    PLATFORM_ICONS = "platform_icons",
    LANGUAGE = "language",
    THREADS = "threads",
    LIST_AGE_DAYS = "list_age_days",
    SAVE_COPIES = "save_copies",
    WHILE_PLAYING = "while_playing",
    START_FULLSCREEN = "start_fullscreen",
    ATTRACT_MINUTES = "attract_minutes",
    SCREENSAVER_MINUTES = "screensaver_minutes",
    MUSIC_DIR = "music_dir",
    MUSIC_VOLUME = "music_volume",
    MUSIC_SHUFFLE = "music_shuffle",
    /// The fullscreen game page's details, comma-separated.
    FS_DETAILS = "fs_details",
    /// The fullscreen bookshelf, as JSON.
    FS_BOOKSHELF = "fs_bookshelf",
    REGIONS = "regions",
    UNPACK_CACHE = "unpack_cache",
    UNPACK_CACHE_DAYS = "unpack_cache_days",
    /// The fullscreen theme and each theme's options, as JSON.
    FS_THEME = "fs_theme",
    /// RetroAchievements (milestone 28): the user name, the connect token
    /// emulators sign in with, the Web API key the Achievements page reads
    /// with, and the options, as JSON.
    CHEEVOS_USER = "cheevos_user",
    CHEEVOS_TOKEN = "cheevos_token",
    CHEEVOS_WEB_KEY = "cheevos_web_key",
    CHEEVOS = "cheevos",
    /// The Dashboard's news feeds turned on, comma-separated ids
    /// (`news::FEEDS`); empty: no news. Unset: the default feeds.
    NEWS_FEEDS = "news_feeds",
    /// The Dashboard's cards, their order and sizes, as JSON
    /// (`dashboard::layout`).
    DASHBOARD_LAYOUT = "dashboard_layout",
    /// The folder `Saves/` is copied to (`library/saves_copy.rs`).
    SAVES_COPY_DIR = "saves_copy_dir",
}

/// The logo picker's old row (gone 2026-10-19): saving settings deletes it.
pub const LOGO: &str = "logo";

/// Emulator Settings' rows: `emu.<scope>.<setting>` (also the prefix of a
/// game's own settings in `user_games`).
pub const EMU_PREFIX: &str = "emu.";

// romforge's own bookkeeping, which Reset's "Settings" leaves.

/// Set when DATs changed in a batch and the library still has to be
/// identified again (kept in the database, so a failed batch or a crash
/// doesn't leave stale matches).
pub const NEEDS_IDENTIFY: &str = "needs_identify";
/// Where the database last saw its RomForge folder.
pub const HOME_ROOT: &str = "home_root";
/// The RetroBIOS list the firmware index was built from.
pub const FIRMWARE_INDEX: &str = "firmware_index";
/// `list:checked:<system>`: when a system's DATs and lists were checked.
pub const LIST_CHECKED: &str = "list:checked:";
/// `tosec:done:<system>:<name>`: a TOSEC DAT set imported whole.
pub const TOSEC_DONE: &str = "tosec:done:";
/// `platform_emulator:<system>`: the emulator the user picked for a
/// platform (`launch/default.rs`); Reset's "Settings" wipes it.
pub const PLATFORM_EMULATOR: &str = "platform_emulator:";
/// `http:<url>`: the ETag or Last-Modified kept for a download.
pub const HTTP_VALIDATOR: &str = "http:";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_unique_and_bookkeeping_is_not_the_owners() {
        let mut seen = std::collections::BTreeSet::new();
        for k in OWNER {
            assert!(seen.insert(*k), "{k} twice");
        }
        for k in [LOGO, NEEDS_IDENTIFY, HOME_ROOT, FIRMWARE_INDEX] {
            assert!(!OWNER.contains(&k), "{k}");
        }
        for p in [
            EMU_PREFIX,
            PLATFORM_EMULATOR,
            LIST_CHECKED,
            TOSEC_DONE,
            HTTP_VALIDATOR,
        ] {
            assert!(!OWNER.iter().any(|k| k.starts_with(p)), "{p}");
        }
    }
}
