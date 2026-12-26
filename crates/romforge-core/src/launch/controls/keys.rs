//! Each emulator's own keyboard hotkeys for romforge's actions, which
//! romforge's virtual keyboard ([`super::uinput`]) presses when the pad's
//! chord or the radial menu asks ([`tables`]). Read in each one's source
//! (December 2026, their default branches):
//!
//! - DuckStation (`hotkeys.cpp`) and PCSX2 (`Hotkeys.cpp`,
//!   `SIO/Pad/Pad.cpp`): romforge writes their `[Hotkeys]` itself, their
//!   defaults where they have one, a free key where they have none.
//! - Dolphin, PPSSPP, melonDS, Flycast, Azahar and mGBA have actions with
//!   no key by default: romforge binds those in its copy of their config
//!   ([`config`] says how), and the rest are their defaults.
//! - The others use their own defaults (romforge doesn't write them):
//!   Lime3DS and Citra (Azahar's line), RPCS3 (`shortcut_settings.cpp`;
//!   not its save state, which ends the game), Cemu (`wxCemuConfig.cpp`),
//!   xemu (`xui/menubar.cc`, `xui/main.cc`; F5 is a snapshot romforge
//!   names, `[general.snapshots.shortcuts]`), MAME (`emu/inpttype.ipp`; a
//!   state asks for its slot, so `1` follows), the yuzu line (Eden's
//!   `uisettings.cpp`), Mednafen (`drivers/input.cpp`), ScummVM
//!   (`backends/`, `engines/engine.cpp`), DOSBox Staging (`mapper`) and
//!   DOSBox-X (its host key).
//! - Not here: Ryujinx, whose source couldn't be read.
//!
//! A key here is a key's place on the keyboard (Linux key codes), so with
//! a layout that moves letters (AZERTY), Ctrl+M and the like may land
//! elsewhere; the F keys and Tab don't move.

use crate::hotkeys::Action;

mod config;
mod tables;
use tables::{table, written};

/// How an action is pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    /// Pressed and let go.
    Tap(&'static [u16]),
    /// Held while the chord is (fast forward, rewind).
    Hold(&'static [u16]),
    /// Tapped when the chord goes down and again when it is let go (a
    /// toggle standing in for a held action).
    Toggle(&'static [u16]),
    /// Tapped, then the second tapped a moment later (MAME's slot).
    Then(&'static [u16], &'static [u16]),
}

/// How `a` is pressed in `family`'s emulator, if it has a key for it.
pub fn press(family: &str, a: Action) -> Option<Press> {
    written(family)
        .iter()
        .find(|(x, ..)| *x == a)
        .map(|(.., p)| *p)
        .or_else(|| table(family).iter().find(|(x, _)| *x == a).map(|(_, p)| *p))
}

/// Whether `family`'s emulator has any key romforge presses.
pub fn has_keys(family: &str) -> bool {
    !written(family).is_empty() || !table(family).is_empty()
}

/// The `[Hotkeys]` bindings romforge writes for `family` (DuckStation and
/// PCSX2): (name, binding).
pub fn bindings(family: &str) -> impl Iterator<Item = (&'static str, &'static str)> {
    written(family)
        .iter()
        .map(|(_, name, binding, _)| (*name, *binding))
}

/// A game of `emulator` starting with its keys pressed by romforge: its
/// channel, the keyboard made ready, and its config binding what has no
/// key by default ([`config::bind`]).
pub(in crate::launch) fn prepare(
    emulator: &str,
    dir: &std::path::Path,
    p: &mut crate::launch::owned::Prepare,
) {
    p.control = Some(super::Channel::Keys {
        back_menu: emulator == "flycast" && config::flycast_back_is_menu(dir),
    });
    super::uinput::warm();
    config::bind(emulator, dir, p);
}

/// Every key the tables press is one the virtual keyboard has.
#[cfg(test)]
pub(super) fn all_presses() -> Vec<(&'static str, Action, Press)> {
    tables::FAMILIES
        .iter()
        .flat_map(|f| {
            let own = written(f).iter().map(|(a, .., p)| (*f, *a, *p));
            own.chain(table(f).iter().map(|(a, p)| (*f, *a, *p)))
        })
        .collect()
}
