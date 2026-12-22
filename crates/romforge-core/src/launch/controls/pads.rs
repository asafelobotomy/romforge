//! The first pad, for emulators whose own default is the keyboard: on a
//! handheld in Game Mode (a Steam Deck, or another under Bazzite,
//! ChimeraOS or SteamOS) there is no keyboard, so a game couldn't be
//! played. Each one's default was read in its source:
//!
//! - DuckStation and PCSX2 (`SetDefaultControllerConfig`) map only the
//!   "Keyboard" device; their setup wizard, which romforge's config turns
//!   off, maps a gamepad. romforge fills in `[Pad1]` for `SDL-0` with the
//!   bindings their automapper gives a gamepad (`SDLInputSource.cpp`; the
//!   names are `analog_controller.cpp`'s and `PadDualshock2.cpp`'s).
//! - Azahar and Lime3DS (`config.cpp`) start from keyboard bindings.
//!   Their SDL bindings take `api:controller,maptype:all`, any connected
//!   pad (`sdl_impl.cpp`), so no pad's id is needed; buttons by position,
//!   as their own automapper does for an Xbox layout
//!   (`xinput_to_3ds_mapping`). Citra's last build has no `maptype`.
//! - melonDS (`Config.cpp`) leaves every pad binding at `-1`. Its bindings
//!   are SDL joystick numbers, not a gamepad's (`EmuInstanceInput.cpp`):
//!   these are an Xbox layout's as Linux and SDL number them, which is
//!   Steam Input's virtual pad on a Deck and most pads through Steam; the
//!   D-pad is hat 0, or the left stick.
//!
//! Emulators whose bindings name the pad itself get Steam Input's virtual
//! pad wherever it is there (any handheld or desktop under Steam), and
//! the Steam Deck's controller on a Deck ([`deck`]). Only what the user hasn't set is
//! written ([`Fill`]). The guide button stays Steam's.

use crate::launch::owned::{ConfigWrite, Fill, Prepare};

/// DuckStation's and PCSX2's `[Pad1]` names and SDL's gamepad names.
const PS_PAD: &[(&str, &str)] = &[
    ("Up", "DPadUp"),
    ("Right", "DPadRight"),
    ("Down", "DPadDown"),
    ("Left", "DPadLeft"),
    ("Triangle", "Y"),
    ("Circle", "B"),
    ("Cross", "A"),
    ("Square", "X"),
    ("Select", "Back"),
    ("Start", "Start"),
    ("L1", "LeftShoulder"),
    ("R1", "RightShoulder"),
    ("L2", "+LeftTrigger"),
    ("R2", "+RightTrigger"),
    ("L3", "LeftStick"),
    ("R3", "RightStick"),
    ("LUp", "-LeftY"),
    ("LDown", "+LeftY"),
    ("LLeft", "-LeftX"),
    ("LRight", "+LeftX"),
    ("RUp", "-RightY"),
    ("RDown", "+RightY"),
    ("RLeft", "-RightX"),
    ("RRight", "+RightX"),
    ("LargeMotor", "LargeMotor"),
    ("SmallMotor", "SmallMotor"),
];

/// Azahar's buttons and SDL's gamepad button (or trigger axis) numbers
/// (SDL2's `SDL_GameControllerButton`, `SDL_GameControllerAxis`).
const N3DS_BUTTONS: &[(&str, &str)] = &[
    ("button_a", "button:1"),
    ("button_b", "button:0"),
    ("button_x", "button:3"),
    ("button_y", "button:2"),
    ("button_up", "button:11"),
    ("button_down", "button:12"),
    ("button_left", "button:13"),
    ("button_right", "button:14"),
    ("button_l", "button:9"),
    ("button_r", "button:10"),
    ("button_start", "button:6"),
    ("button_select", "button:4"),
    ("button_zl", "axis:4,direction:+,threshold:0.5"),
    ("button_zr", "axis:5,direction:+,threshold:0.5"),
];

const N3DS_ANALOGS: &[(&str, &str)] = &[
    ("circle_pad", "axis_x:0,axis_y:1,deadzone:0.1"),
    ("c_stick", "axis_x:2,axis_y:3,deadzone:0.1"),
];

/// melonDS's buttons and their joystick values: a button number, `0x100 |
/// hat << 4 | direction` for a hat, and `0x10000 | axis << 24 | sign << 20`
/// (0 +, 1 -) added for an axis, the button half `0xFFFF` when there is
/// none.
const DS_JOYSTICK: &[(&str, u32)] = &[
    ("A", 1),
    ("B", 0),
    ("X", 3),
    ("Y", 2),
    ("L", 4),
    ("R", 5),
    ("Select", 6),
    ("Start", 7),
    ("Up", 0x101 | 0x10000 | (1 << 24) | (1 << 20)),
    ("Right", 0x102 | 0x10000),
    ("Down", 0x104 | 0x10000 | (1 << 24)),
    ("Left", 0x108 | 0x10000 | (1 << 20)),
];

/// What `emulator` (its settings name) needs filled in for the first pad,
/// added to `p` beside the settings file romforge writes for it.
pub(in crate::launch) fn pad(emulator: &str, dir: &std::path::Path, p: &mut Prepare) {
    let seen = deck::Seen::now();
    if seen.any() {
        deck::deck(emulator, dir, &seen, p);
    }
    let file = |suffix: &str| {
        p.writes
            .iter()
            .find(|w| w.path.ends_with(suffix))
            .map(|w| (w.path.clone(), w.format))
    };
    let (keys, unset, (path, format)): (Vec<(String, String)>, &[&str], _) = match emulator {
        "duckstation" | "pcsx2" => {
            let Some(f) = p.writes.first().map(|w| (w.path.clone(), w.format)) else {
                return;
            };
            let keys = PS_PAD
                .iter()
                .map(|(k, b)| (format!("[Pad1]{k}"), format!("SDL-0/{b}")))
                .collect();
            (keys, &[], f)
        }
        "azahar" | "lime3ds" => {
            let Some(f) = file(crate::launch::owned::files::CITRA_QT) else {
                return;
            };
            let sdl = "engine:sdl,api:controller,maptype:all,guid:0,port:0";
            let mut keys: Vec<(String, String)> = N3DS_BUTTONS
                .iter()
                .chain(N3DS_ANALOGS)
                .map(|(k, b)| (format!("[Controls]profiles\\1\\{k}"), format!("\"{sdl},{b}\"")))
                .collect();
            keys.push(("[Controls]profiles\\size".into(), "1".into()));
            (keys, &[], f)
        }
        "melonds" => {
            let Some(f) = file(crate::launch::owned::files::MELONDS) else {
                return;
            };
            let keys = DS_JOYSTICK
                .iter()
                .map(|(k, v)| (format!("[Instance0.Joystick]{k}"), v.to_string()))
                .collect();
            (keys, &["-1"], f)
        }
        _ => return,
    };
    p.fill.push(Fill::keys(
        ConfigWrite {
            path,
            format,
            keys,
            remove: Vec::new(),
        },
        unset,
    ));
}

mod deck;

#[cfg(test)]
mod tests;
