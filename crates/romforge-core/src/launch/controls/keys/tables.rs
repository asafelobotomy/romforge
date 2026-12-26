//! Each emulator's keys for romforge's actions ([`super`] says where they
//! were read).

use super::Press::{self, *};
use crate::hotkeys::Action::{self, *};
use crate::launch::controls::uinput::key::*;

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
    (Reset, Tap(&[INSERT])),
    (Screenshot, Tap(&[F9])),
    (Mute, Tap(&[DELETE])),
];

/// Its rewind goes back one step a press.
const PPSSPP: &[(Action, Press)] = &[
    (Menu, Tap(&[LEFTCTRL, F9])),
    (SaveState, Tap(&[F2])),
    (LoadState, Tap(&[F4])),
    (FastForward, Hold(&[TAB])),
    (Rewind, Tap(&[BACKSPACE])),
    (Pause, Tap(&[F8])),
    (Reset, Tap(&[F6])),
    (Screenshot, Tap(&[F10])),
    (Mute, Tap(&[F7])),
];

const MGBA: &[(Action, Press)] = &[
    (SaveState, Tap(&[LEFTSHIFT, F1])),
    (LoadState, Tap(&[F1])),
    (FastForward, Hold(&[TAB])),
    (Rewind, Hold(&[GRAVE])),
    (Pause, Tap(&[LEFTCTRL, P])),
    (Reset, Tap(&[LEFTCTRL, R])),
    (Screenshot, Tap(&[F12])),
    (Mute, Tap(&[LEFTCTRL, LEFTSHIFT, M])),
];

/// It has no screenshot, and no mute in 1.1.
const MELONDS: &[(Action, Press)] = &[
    (SaveState, Tap(&[LEFTSHIFT, F1])),
    (LoadState, Tap(&[F1])),
    (FastForward, Hold(&[F10])),
    (Pause, Tap(&[F11])),
    (Reset, Tap(&[INSERT])),
];

/// It has no reset or mute.
const FLYCAST: &[(Action, Press)] = &[
    (Menu, Tap(&[TAB])),
    (SaveState, Tap(&[F2])),
    (LoadState, Tap(&[F4])),
    (FastForward, Toggle(&[SPACE])),
    (Pause, Tap(&[F8])),
    (Screenshot, Tap(&[F12])),
];

const AZAHAR: &[(Action, Press)] = &[
    (SaveState, Tap(&[LEFTCTRL, C])),
    (LoadState, Tap(&[LEFTCTRL, V])),
    (FastForward, Toggle(&[LEFTSHIFT, F12])),
    (Pause, Tap(&[F4])),
    (Reset, Tap(&[F6])),
    (Screenshot, Tap(&[LEFTCTRL, P])),
    (Mute, Tap(&[LEFTCTRL, M])),
];

/// Lime3DS and Citra: Azahar's line, without its turbo shortcut.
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

const MAME: &[(Action, Press)] = &[
    (Menu, Tap(&[TAB])),
    (SaveState, Then(&[F6], &[N1])),
    (LoadState, Then(&[F7], &[N1])),
    (FastForward, Hold(&[INSERT])),
    (Pause, Tap(&[F5])),
    (Reset, Tap(&[F3])),
    (Screenshot, Tap(&[F12])),
];

/// The yuzu line (Eden, Citron, yuzu): no states.
const YUZU_LINE: &[(Action, Press)] = &[
    (FastForward, Toggle(&[LEFTCTRL, U])),
    (Pause, Tap(&[F4])),
    (Reset, Tap(&[F6])),
    (Screenshot, Tap(&[LEFTCTRL, P])),
    (Mute, Tap(&[LEFTCTRL, M])),
];

const MEDNAFEN: &[(Action, Press)] = &[
    (SaveState, Tap(&[F5])),
    (LoadState, Tap(&[F7])),
    (FastForward, Hold(&[GRAVE])),
    (Rewind, Hold(&[BACKSPACE])),
    (Pause, Tap(&[PAUSE])),
    (Reset, Tap(&[F10])),
    (Screenshot, Tap(&[F9])),
];

/// Its own menu saves and loads, whatever the game's engine.
const SCUMMVM: &[(Action, Press)] = &[
    (Menu, Tap(&[LEFTCTRL, F5])),
    (Screenshot, Tap(&[LEFTALT, S])),
    (Mute, Tap(&[LEFTCTRL, U])),
];

/// Its keys all take Ctrl or Alt, so none is one a DOS game uses alone.
const DOSBOX_STAGING: &[(Action, Press)] = &[
    (FastForward, Hold(&[LEFTALT, F12])),
    (Pause, Tap(&[LEFTALT, PAUSE])),
    (Reset, Tap(&[LEFTCTRL, LEFTALT, HOME])),
    (Screenshot, Tap(&[LEFTCTRL, F5])),
    (Mute, Tap(&[LEFTCTRL, F8])),
];

/// F12 is its host key. Its states ask for a remark first, and its turbo
/// key can switch back by itself (seen with 2024.03.01), so not those.
const DOSBOX_X: &[(Action, Press)] = &[(Screenshot, Tap(&[F12, P]))];

pub(super) fn table(family: &str) -> &'static [(Action, Press)] {
    match family {
        "dolphin" => DOLPHIN,
        "ppsspp" => PPSSPP,
        "mgba" => MGBA,
        "melonds" => MELONDS,
        "flycast" => FLYCAST,
        "azahar" => AZAHAR,
        "lime3ds" | "citra" => CITRA_LINE,
        "rpcs3" => RPCS3,
        "cemu" => CEMU,
        "xemu" => XEMU,
        "mame" => MAME,
        "eden" | "citron" | "yuzu" => YUZU_LINE,
        "mednafen" => MEDNAFEN,
        "scummvm" => SCUMMVM,
        "dosbox-staging" => DOSBOX_STAGING,
        "dosbox-x" => DOSBOX_X,
        _ => &[],
    }
}

pub(super) fn written(family: &str) -> &'static [(Action, &'static str, &'static str, Press)] {
    match family {
        "duckstation" => DUCKSTATION,
        "pcsx2" => PCSX2,
        _ => &[],
    }
}

/// Every family with a table here, for tests.
#[cfg(test)]
pub(super) const FAMILIES: &[&str] = &[
    "duckstation",
    "pcsx2",
    "dolphin",
    "ppsspp",
    "mgba",
    "melonds",
    "flycast",
    "azahar",
    "lime3ds",
    "citra",
    "rpcs3",
    "cemu",
    "xemu",
    "mame",
    "eden",
    "citron",
    "yuzu",
    "mednafen",
    "scummvm",
    "dosbox-staging",
    "dosbox-x",
];
