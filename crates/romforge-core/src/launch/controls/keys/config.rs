//! What romforge writes in its copy of an emulator's config so the keys in
//! [`super::tables`] do what they say: the actions that have no key by
//! default get one, and the rest are set to their defaults, so a key moved
//! in the emulator's own settings never leaves the ring pressing nothing.
//! Read at the release named, and tried in the ones marked *:
//!
//! - Dolphin (2609, `HotkeyManager.cpp`): `Config/Hotkeys.ini`. A key the
//!   file leaves out has none, so without a file yet its defaults are
//!   written first. Reset and mute have none by default.
//! - PPSSPP * (1.20.4, `KeyMap.cpp`): `PSP/SYSTEM/controls.ini`, the same.
//!   Its default pad map opens the pause menu on L2, which is half of
//!   romforge's rewind chord, so L2 is taken off it; and it looks for L and
//!   R on buttons its own SDL code never sends (`SDLJoystick.cpp` sends 193
//!   and 192, `KeyMapDefaults.cpp` binds 194 and 195), so those are put
//!   right where they are still the default. With
//!   `--escape-exit` any single key for the pause menu quits instead (not
//!   just Escape), so the menu's is Ctrl+F9, a combination.
//! - melonDS * (1.1, `Config.cpp`): `[Instance0.Keyboard]`, Qt key codes,
//!   all `-1` by default but the states.
//! - Flycast * (2.7, `mapping.cpp`): `mappings/SDL_Keyboard.cfg`, SDL scan
//!   codes; only when there is none yet (its lines are numbered, not named).
//! - Azahar (2126, `config.cpp`): its turbo shortcut has no key.
//! - mGBA * (0.10, `ShortcutController.cpp`): mute has none.
//! - xemu: F5 is a snapshot romforge names, where the user has named none.

use std::path::Path;

use crate::launch::owned::{ConfigWrite, Fill, Format, Prepare, files};

/// The snapshot xemu's F5 saves and loads (`[general.snapshots.shortcuts]f5`).
const XEMU_SNAPSHOT: &str = "romforge";

fn write(path: std::path::PathBuf, format: Format, section: &str, keys: &[(&str, &str)]) -> ConfigWrite {
    ConfigWrite {
        path,
        format,
        keys: keys
            .iter()
            .map(|(k, v)| (format!("[{section}]{k}"), (*v).to_owned()))
            .collect(),
        remove: Vec::new(),
    }
}

/// Bind `emulator`'s keys in its config in `dir`.
pub(super) fn bind(emulator: &str, dir: &Path, p: &mut Prepare) {
    let set = |file: &str, format, section, keys: &[(&str, &str)]| {
        Fill::set(write(dir.join(file), format, section, keys))
    };
    match emulator {
        "dolphin" => {
            let file = dir.join(files::DOLPHIN_HOTKEYS);
            p.fill.push(Fill::missing(file, dolphin_defaults()));
            p.fill
                .push(set(files::DOLPHIN_HOTKEYS, Format::Ini, "Hotkeys", DOLPHIN));
        }
        "ppsspp" => {
            let file = dir.join(files::PPSSPP_CONTROLS);
            p.fill
                .push(Fill::missing(file.clone(), PPSSPP_DEFAULTS.to_owned()));
            p.fill
                .push(set(files::PPSSPP_CONTROLS, Format::Ini, "ControlMapping", PPSSPP));
            let shoulders = write(file, Format::Ini, "ControlMapping", PPSSPP_SHOULDERS);
            p.fill.push(Fill::keys(shoulders, PPSSPP_SHOULDERS_WRONG));
        }
        "melonds" => p
            .fill
            .push(set(files::MELONDS, Format::Toml, "Instance0.Keyboard", MELONDS)),
        "flycast" => {
            let file = dir.join(FLYCAST_MAPPINGS).join("SDL_Keyboard.cfg");
            p.fill.push(Fill::missing(file, flycast_keyboard()));
        }
        "azahar" => {
            // Its settings file is in a folder of its own name.
            let Some(path) = p
                .writes
                .iter()
                .find(|w| w.path.ends_with(files::CITRA_QT))
                .map(|w| w.path.clone())
            else {
                return;
            };
            p.fill
                .push(Fill::set(write(path, Format::QtIni, "Shortcuts", AZAHAR)));
        }
        "mgba" => p.fill.push(set(files::MGBA_QT, Format::Ini, "shortcutKey", MGBA)),
        "xemu" => {
            let w = write(
                dir.join(files::XEMU),
                Format::Toml,
                "general.snapshots.shortcuts",
                &[("f5", &format!("\"{XEMU_SNAPSHOT}\""))],
            );
            p.fill.push(Fill::keys(w, &[""]));
        }
        _ => {}
    }
}

const DOLPHIN: &[(&str, &str)] = &[
    ("General/Toggle Pause", "F10"),
    ("General/Reset", "Insert"),
    ("General/Take Screenshot", "F9"),
    ("Volume/Volume Toggle Mute", "Delete"),
    ("Emulation Speed/Disable Emulation Speed Limit", "Tab"),
    ("Load State/Load State Slot 1", "F1"),
    ("Save State/Save State Slot 1", "@(Shift+F1)"),
];

/// Its own defaults (`HotkeyManager::LoadDefaults`), without the ones for
/// its own windows (achievements, the toy portals, an emulated GBA's).
fn dolphin_defaults() -> String {
    let mut out = String::from(
        "[Hotkeys]\nDevice = XInput2/0/Virtual core pointer\nGeneral/Open = @(Ctrl+O)\n\
         General/Stop = Escape\n\
         General/Toggle Fullscreen = @(Alt+Return)\nStepping/Step Into = F11\n\
         Stepping/Step Over = @(Shift+F10)\nStepping/Step Out = @(Shift+F11)\n\
         Breakpoint/Toggle Breakpoint = @(Shift+F9)\nWii/Connect Wii Remote 1 = @(Alt+F5)\n\
         Wii/Connect Wii Remote 2 = @(Alt+F6)\nWii/Connect Wii Remote 3 = @(Alt+F7)\n\
         Wii/Connect Wii Remote 4 = @(Alt+F8)\nWii/Connect Balance Board = @(Alt+F9)\n\
         Other State Hotkeys/Undo Load State = F12\n\
         Other State Hotkeys/Undo Save State = @(Shift+F12)\n",
    );
    for n in 1..=8 {
        out.push_str(&format!(
            "Load State/Load State Slot {n} = F{n}\nSave State/Save State Slot {n} = @(Shift+F{n})\n"
        ));
    }
    out
}

/// Device 1 is the keyboard, 10 the first pad; Android's key codes, a
/// combination's joined by `:`.
const PPSSPP: &[(&str, &str)] = &[
    ("Pause", "1-113:1-139,1-111"),
    ("Save State", "1-132"),
    ("Load State", "1-134"),
    ("Fast-forward", "1-61"),
    ("Rewind", "1-67"),
    ("Pause (no menu)", "1-138"),
    ("Reset", "1-136"),
    ("Screenshot", "1-140"),
    ("Mute toggle", "1-137"),
];

const PPSSPP_SHOULDERS: &[(&str, &str)] = &[("L", "1-45,10-193"), ("R", "1-51,10-192")];
const PPSSPP_SHOULDERS_WRONG: &[&str] = &["1-45,10-194", "1-51,10-195"];

/// The file it writes itself on its first run (seen with 1.20.4), without
/// the actions [`PPSSPP`] sets.
const PPSSPP_DEFAULTS: &str = "[ControlMapping]
Up = 1-19,10-19
Down = 1-20,10-20
Left = 1-21,10-21
Right = 1-22,10-22
Circle = 1-52,10-190
Cross = 1-54,10-189
Square = 1-29,10-191
Triangle = 1-47,10-188
Start = 1-62,10-197
Select = 1-66,10-196
L = 1-45,10-193
R = 1-51,10-192
An.Up = 1-37,10-4003
An.Down = 1-39,10-4002
An.Left = 1-38,10-4001
An.Right = 1-40,10-4000
Analog limiter = 1-60
RapidFire = 1-59
SpeedToggle = 1-68
Analog speed = 10-4036
Toggle Debugger = 1-142
";

/// Qt's F10, F11 and Insert.
const MELONDS: &[(&str, &str)] = &[
    ("HK_FastForward", "16777273"),
    ("HK_Pause", "16777274"),
    ("HK_Reset", "16777222"),
];

const AZAHAR: &[(&str, &str)] = &[("Main%20Window\\Toggle%20Turbo%20Mode\\KeySeq", "Shift+F12")];

const MGBA: &[(&str, &str)] = &[("mute", "Ctrl+Shift+M")];

const FLYCAST_MAPPINGS: &str = "flycast/mappings";

/// Its default keyboard (`keyboard_device.h`) and F2, F4 and F8 for what
/// has no key there.
fn flycast_keyboard() -> String {
    const BINDS: &[(u8, &str)] = &[
        (27, "btn_a"),
        (6, "btn_b"),
        (22, "btn_x"),
        (7, "btn_y"),
        (4, "btn_d"),
        (82, "btn_dpad1_up"),
        (81, "btn_dpad1_down"),
        (80, "btn_dpad1_left"),
        (79, "btn_dpad1_right"),
        (40, "btn_start"),
        (9, "btn_trigger_left"),
        (25, "btn_trigger_right"),
        (12, "btn_analog_up"),
        (14, "btn_analog_down"),
        (13, "btn_analog_left"),
        (15, "btn_analog_right"),
        (43, "btn_menu"),
        (44, "btn_fforward"),
        (69, "btn_screenshot"),
        (59, "btn_quick_save"),
        (61, "btn_jump_state"),
        (65, "btn_pause"),
    ];
    let mut out = String::from("[digital]\n");
    for (i, (code, name)) in BINDS.iter().enumerate() {
        out.push_str(&format!("bind{i} = {code}:{name}\n"));
    }
    out.push_str(
        "\n[emulator]\ndead_zone = 10\nmapping_name = Keyboard\nrumble_power = 100\nsaturation = 100\n\
         version = 3\n",
    );
    out
}

/// Whether a pad's Back button opens Flycast's menu, as its default pad
/// map has it: every pad without a map of the user's own, or whose map
/// still has the menu on a button.
pub(super) fn flycast_back_is_menu(dir: &Path) -> bool {
    let own: Vec<String> = std::fs::read_dir(dir.join(FLYCAST_MAPPINGS))
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|f| {
            let name = f.file_name().to_string_lossy().into_owned();
            name.starts_with("SDL_") && !name.starts_with("SDL_Keyboard") && !name.contains("Mouse")
        })
        .filter_map(|f| std::fs::read_to_string(f.path()).ok())
        .collect();
    own.is_empty() || own.iter().any(|t| t.contains("btn_menu"))
}

#[cfg(test)]
mod tests;
