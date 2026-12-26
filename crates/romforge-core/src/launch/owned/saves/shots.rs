//! Screenshots in `Screenshots/<system>/`, where RetroArch's go and the
//! game's page looks (`library/screenshots.rs`, which knows a game's by
//! its file's name: mGBA's and Mednafen's are named so, the others'
//! aren't, but are at least in one place). Read in each emulator's source,
//! and tried with mGBA 0.10.2, Mednafen 1.29, MAME 0.264 and ScummVM 2.8:
//!
//! - DuckStation: `[Folders] Screenshots`; PCSX2: `[Folders] Snapshots`.
//! - mGBA: `[ports.qt] screenshotPath` (unset: beside the ROM).
//! - Mednafen: `filesys.path_snap`.
//! - MAME: `snapshot_directory` (default `snap`, from the working folder).
//! - ScummVM: `screenshotpath` (unset: the working folder).
//!
//! The rest have no key for it, or keep them with their own files. A
//! folder the user set in Emulator Settings stays theirs.

use std::path::Path;

use super::{Key, set};
use crate::home::Home;
use crate::launch::owned::{Format, Prepare, files};
use crate::systems::System;

/// Point `name`'s screenshots at `system`'s folder in `p` (its config in
/// `dir`).
pub(super) fn point(name: &str, home: &Home, system: &System, dir: &Path, p: &mut Prepare) {
    let to = home.screenshots().join(system.key);
    let s = to.to_string_lossy().into_owned();
    let (file, format, key, value) = match name {
        "duckstation" => (files::DS, Format::Ini, "[Folders]Screenshots", s),
        "pcsx2" => (files::PCSX2, Format::Ini, "[Folders]Snapshots", s),
        "mgba" => (files::MGBA, Format::Ini, "[ports.qt]screenshotPath", s),
        "mednafen" => (files::MEDNAFEN, Format::Spaced, "filesys.path_snap", s),
        "mame" => (
            files::MAME,
            Format::Spaced,
            "snapshot_directory",
            format!("\"{s}\""),
        ),
        "scummvm" => (files::SCUMMVM, Format::Ini, "[scummvm]screenshotpath", s),
        _ => return,
    };
    p.dirs.push(to);
    let k = Key {
        file: dir.join(file),
        format,
        key,
        value,
    };
    set(p, k, false);
}
