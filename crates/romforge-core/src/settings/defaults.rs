//! Settings as a new library has them, and the choices some settings have.

use super::*;

impl Default for Settings {
    fn default() -> Self {
        Self {
            source_dir: None,
            library_dir: None,
            keep_originals: false,
            in_place: false,
            staging_dir: None,
            bios_leave_in_place: true,
            keys: Keys::default(),
            show_empty_media: false,
            region_flags: true,
            scan_downloads: false,
            scan_imports: default_scan_imports(),
            show_missing_versions: false,
            auto_identify: false,
            arcade_first: String::new(),
            regions: Vec::new(),
            language: String::new(),
            video_snaps: false,
            platform_icons: String::new(),
            threads: 0,
            list_age_days: default_list_age(),
            save_copies: crate::saves::backup::default_keep(),
            while_playing: default_while_playing(),
            start_fullscreen: false,
            attract_minutes: 0,
            screensaver_minutes: 0,
            music_dir: None,
            music_volume: default_volume(),
            music_shuffle: true,
            fs_details: default_fs_details(),
            fs_bookshelf: Bookshelf::default(),
        }
    }
}

pub(super) fn default_volume() -> u32 {
    40
}

/// The choices for [`Settings::attract_minutes`] and
/// [`Settings::screensaver_minutes`].
pub const ATTRACT_MINUTES: &[u32] = &[0, 3, 5, 10];
pub const SCREENSAVER_MINUTES: &[u32] = &[0, 10, 30];

pub(super) fn default_while_playing() -> String {
    "tray".into()
}

pub(super) fn default_scan_imports() -> String {
    "block".into()
}

/// The choices for [`Settings::scan_imports`].
pub const SCAN_IMPORTS: &[&str] = &["block", "warn", "off"];

/// The choices for [`Settings::while_playing`].
pub const WHILE_PLAYING: &[&str] = &["tray", "minimise", "stay"];

/// The choices for [`Settings::arcade_first`]: each arcade system's key
/// and name, in the systems table's order.
pub fn arcade_choices() -> Vec<(&'static str, &'static str)> {
    crate::systems::SYSTEMS
        .iter()
        .filter(|s| s.arcade)
        .map(|s| (s.key, s.name))
        .collect()
}

pub(super) fn default_list_age() -> u32 {
    30
}

/// `[0, 10, 30]` as "0, 10, 30", for the errors.
pub(super) fn list(choices: &[u32]) -> String {
    choices.iter().map(u32::to_string).collect::<Vec<_>>().join(", ")
}

pub(super) fn default_true() -> bool {
    true
}
