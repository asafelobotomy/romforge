//! RetroArch's entry in the table of emulators (`table.rs`).

use super::known::{Ability, KnownEmulator, emu};

pub const RETROARCH_FLATPAK: &str = "org.libretro.RetroArch";

/// RetroArch; each system's cores come from its `cores` column.
/// Checked with `retroarch --help` (1.22.2).
pub const RETROARCH: KnownEmulator = emu(
    "retroarch",
    "RetroArch",
    &["retroarch"],
    RETROARCH_FLATPAK,
    &["-L", "{core}", "{rom}"],
    true,
)
.can(&[Ability::ImportSetup])
.fullscreen(&["-f"])
.config(&[
    "--config",
    "{config}/retroarch.cfg",
    "--appendconfig",
    "{config}/systems/{system}.cfg",
]);
