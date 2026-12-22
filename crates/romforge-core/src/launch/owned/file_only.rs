//! Emulators that only get a settings file of romforge's own.

use std::path::Path;

use super::{ConfigWrite, Format, Prepare, existing, files};
use crate::launch::KnownEmulator;

/// The emulators romforge only points at its own settings file (the
/// table's `config` flags): DOSBox Staging, DOSBox-X, ScummVM and MAME,
/// that copy started from the user's own.
pub(super) fn file_only(e: &KnownEmulator, dir: &Path, user: Option<&existing::UserDirs>) -> Option<Prepare> {
    let (file, format) = match e.settings_name() {
        "dosbox-staging" => (files::STAGING, Format::Ini),
        "dosbox-x" => (files::DOSBOX_X, Format::Ini),
        "scummvm" => (files::SCUMMVM, Format::Ini),
        "mame" => (files::MAME, Format::Spaced),
        _ => return None,
    };
    // ScummVM goes back to its own launcher when a game ends only if told
    // to; a config seeded from yours might.
    let keys = match e.settings_name() {
        "scummvm" => vec![(
            "[scummvm]gui_return_to_launcher_at_exit".to_owned(),
            "false".to_owned(),
        )],
        _ => Vec::new(),
    };
    Some(Prepare {
        dirs: vec![dir.to_path_buf()],
        writes: vec![ConfigWrite {
            path: dir.join(file),
            format,
            keys,
            remove: Vec::new(),
        }],
        seeds: existing::seed(e, dir, user).into_iter().collect(),
        ..Prepare::default()
    })
}
