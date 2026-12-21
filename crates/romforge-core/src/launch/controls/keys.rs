//! Each emulator's own keyboard hotkeys for romforge's actions, which
//! romforge's virtual keyboard ([`super::uinput`]) presses when the pad's
//! chord or the radial menu asks. Read in each one's source (December
//! 2026, their default branches):
//!
//! - DuckStation (`hotkeys.cpp`) and PCSX2 (`Hotkeys.cpp`,
//!   `SIO/Pad/Pad.cpp`): romforge writes their `[Hotkeys]` itself, their
//!   defaults where they have one, a free key where they have none.
//! - The rest use their own defaults (romforge doesn't write them):
//!   Dolphin (`HotkeyManager.cpp`; Tab held is "Disable Emulation Speed
//!   Limit"), PPSSPP (`KeyMapDefaults.cpp`; not Escape, which romforge's
//!   `--escape-exit` makes quit), mGBA (`platform/qt/Window.cpp`), melonDS
//!   (`Window.cpp`, its state slots), Flycast (`keyboard_device.h`; its
//!   fast forward toggles), Azahar (`configuration/config.cpp`; Lime3DS
//!   and Citra, the same line, share them), RPCS3 (`shortcut_settings.cpp`;
//!   not its save state, which ends the game), Cemu
//!   (`wxCemuConfig.cpp`), xemu (`xui/menubar.cc`, `xui/main.cc`; F5 is a
//!   snapshot romforge names, `[general.snapshots.shortcuts]`) and MAME
//!   (`emu/inpttype.ipp`; a state asks for its slot, so `1` follows).
//! - Not here: the Switch emulators, ScummVM and DOSBox (a PC game's own
//!   keys would clash), and Mednafen.
//!
//! A key here is a key's place on the keyboard (Linux key codes), so with
//! a layout that moves letters (AZERTY), Ctrl+M and the like may land
//! elsewhere; the F keys and Tab don't move.

use super::uinput::key::*;
use crate::hotkeys::Action;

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

use Action::*;
use Press::*;

/// DuckStation's `[Hotkeys]` names and bindings, and the keys pressed.
const DUCKSTATION: &[(Action, &str, &str, Press)] = &[
    (Menu, "OpenPauseMenu", "Keyboard/Escape", Tap(&[ESC])),
    (SaveState, "SaveSelectedSaveState", "Keyboard/F2", Tap(&[F2])),
    (LoadState, "LoadSelectedSaveState", "Keyboard/F1", Tap(&[F1])),
    (FastForward, "FastForward", "Keyboard/Tab", Hold(&[TAB])),
    (Rewind, "Rewind", "Keyboard/F5", Hold(&[F5])),
    (Pause, "TogglePause", "Keyboard/Space", Tap(&[SPACE])),
    (Reset, "Reset", "Keyboard/F6", Tap(&[F6])),
    (Screenshot, "Screenshot", "Keyboard/F10", Tap(&[F10])),
    (Mute, "AudioMute", "Keyboard/F7", Tap(&[F7])),
];

/// PCSX2's (no rewind).
const PCSX2: &[(Action, &str, &str, Press)] = &[
    (Menu, "OpenPauseMenu", "Keyboard/Escape", Tap(&[ESC])),
    (SaveState, "SaveStateToSlot", "Keyboard/F1", Tap(&[F1])),
    (LoadState, "LoadStateFromSlot", "Keyboard/F3", Tap(&[F3])),
    (FastForward, "HoldTurbo", "Keyboard/Period", Hold(&[DOT])),
    (Pause, "TogglePause", "Keyboard/Space", Tap(&[SPACE])),
    (Reset, "ResetVM", "Keyboard/F7", Tap(&[F7])),
    (Screenshot, "Screenshot", "Keyboard/F8", Tap(&[F8])),
    (Mute, "Mute", "Keyboard/Control & Keyboard/M", Tap(&[LEFTCTRL, M])),
];

const DOLPHIN: &[(Action, Press)] = &[
    (SaveState, Tap(&[LEFTSHIFT, F1])),
    (LoadState, Tap(&[F1])),
    (FastForward, Hold(&[TAB])),
    (Pause, Tap(&[F10])),
    (Screenshot, Tap(&[F9])),
];

const PPSSPP: &[(Action, Press)] = &[
    (FastForward, Hold(&[TAB])),
    (Rewind, Hold(&[DELETE])),
    (Pause, Tap(&[F8])),
];

const MGBA: &[(Action, Press)] = &[
    (SaveState, Tap(&[LEFTSHIFT, F1])),
    (LoadState, Tap(&[F1])),
    (FastForward, Hold(&[TAB])),
    (Rewind, Hold(&[GRAVE])),
    (Pause, Tap(&[LEFTCTRL, P])),
    (Reset, Tap(&[LEFTCTRL, R])),
    (Screenshot, Tap(&[F12])),
];

const MELONDS: &[(Action, Press)] = &[(SaveState, Tap(&[LEFTSHIFT, F1])), (LoadState, Tap(&[F1]))];

const FLYCAST: &[(Action, Press)] = &[
    (Menu, Tap(&[TAB])),
    (FastForward, Toggle(&[SPACE])),
    (Screenshot, Tap(&[F12])),
];

const CITRA_LINE: &[(Action, Press)] = &[
    (SaveState, Tap(&[LEFTCTRL, C])),
    (LoadState, Tap(&[LEFTCTRL, V])),
    (Pause, Tap(&[F4])),
    (Reset, Tap(&[F6])),
    (Screenshot, Tap(&[LEFTCTRL, P])),
    (Mute, Tap(&[LEFTCTRL, M])),
];

const RPCS3: &[(Action, Press)] = &[
    (Menu, Tap(&[LEFTSHIFT, F10])),
    (Pause, Tap(&[LEFTCTRL, P])),
    (Reset, Tap(&[LEFTCTRL, R])),
    (Screenshot, Tap(&[F12])),
    (Mute, Tap(&[LEFTCTRL, LEFTSHIFT, M])),
];

const CEMU: &[(Action, Press)] = &[(Screenshot, Tap(&[F12]))];

const XEMU: &[(Action, Press)] = &[
    (Menu, Tap(&[F2])),
    (SaveState, Tap(&[LEFTSHIFT, F5])),
    (LoadState, Tap(&[F5])),
    (Pause, Tap(&[LEFTCTRL, P])),
    (Reset, Tap(&[LEFTCTRL, R])),
    (Screenshot, Tap(&[F12])),
];

/// The snapshot xemu's F5 saves and loads (`[general.snapshots.shortcuts]f5`).
pub const XEMU_SNAPSHOT: &str = "romforge";

const MAME: &[(Action, Press)] = &[
    (Menu, Tap(&[TAB])),
    (SaveState, Then(&[F6], &[N1])),
    (LoadState, Then(&[F7], &[N1])),
    (FastForward, Hold(&[INSERT])),
    (Pause, Tap(&[F5])),
    (Reset, Tap(&[F3])),
    (Screenshot, Tap(&[F12])),
];

fn table(family: &str) -> &'static [(Action, Press)] {
    match family {
        "dolphin" => DOLPHIN,
        "ppsspp" => PPSSPP,
        "mgba" => MGBA,
        "melonds" => MELONDS,
        "flycast" => FLYCAST,
        "azahar" | "lime3ds" | "citra" => CITRA_LINE,
        "rpcs3" => RPCS3,
        "cemu" => CEMU,
        "xemu" => XEMU,
        "mame" => MAME,
        _ => &[],
    }
}

fn written(family: &str) -> &'static [(Action, &'static str, &'static str, Press)] {
    match family {
        "duckstation" => DUCKSTATION,
        "pcsx2" => PCSX2,
        _ => &[],
    }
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
/// channel, the keyboard made ready, and xemu's F5 bound to romforge's
/// snapshot where the user hasn't bound it.
pub(in crate::launch) fn prepare(
    emulator: &str,
    dir: &std::path::Path,
    p: &mut crate::launch::owned::Prepare,
) {
    p.control = Some(super::Channel::Keys);
    super::uinput::warm();
    if emulator == "xemu" {
        let write = crate::launch::owned::ConfigWrite {
            path: dir.join(crate::launch::owned::files::XEMU),
            format: crate::launch::Format::Toml,
            keys: vec![(
                "[general.snapshots.shortcuts]f5".to_owned(),
                format!("\"{XEMU_SNAPSHOT}\""),
            )],
            remove: Vec::new(),
        };
        p.fill.push(crate::launch::owned::Fill::keys(write, &[""]));
    }
}

/// Every key the table presses is one the virtual keyboard has.
#[cfg(test)]
pub(super) fn all_presses() -> Vec<Press> {
    ["duckstation", "pcsx2"]
        .iter()
        .flat_map(|f| written(f).iter().map(|(.., p)| *p))
        .chain(
            [
                "dolphin", "ppsspp", "mgba", "melonds", "flycast", "azahar", "rpcs3", "cemu", "xemu", "mame",
            ]
            .iter()
            .flat_map(|f| table(f).iter().map(|(_, p)| *p)),
        )
        .collect()
}
