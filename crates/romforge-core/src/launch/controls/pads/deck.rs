//! The Steam Deck's own controller, for the emulators whose bindings name
//! the pad itself (by its SDL name, SDL GUID or evdev name), so there is
//! no layout to give without knowing which pad. In Game Mode Steam Input
//! presents the Deck's controls as its virtual pad, and SDL reports it as
//! the Deck's own: "Steam Deck Controller", vendor 28de, product 11ff.
//! The names, GUIDs and bindings are the ones EmuDeck ships for the Deck
//! (github.com/dragoonDorise/EmuDeck, `configs/`, December 2026), where
//! they are in daily use, written here in romforge's own form:
//!
//! - Dolphin: `Config/GCPadNew.ini` `[GCPad1]`, `Config/WiimoteNew.ini`
//!   `[Wiimote1]` (a Wii Remote with a Nunchuk, the pointer on the
//!   touchpad as a mouse), SDL device `SDL/0/Steam Deck Controller`.
//! - RPCS3: `input_configs/global/Default.yml`, its evdev handler on
//!   `Microsoft X-Box 360 pad 0` (Steam's virtual pad's evdev name).
//! - Cemu: `controllerProfiles/controller0.xml`, an SDL controller.
//! - Eden, Citron, yuzu: `qt-config.ini` `[Controls] player_0_*`, SDL
//!   joystick numbers by GUID.
//! - Ryujinx: `Config.json` Player1, SDL3 gamepad.
//!
//! Only on a Steam Deck (DMI: Valve's Jupiter or Galileo), and only where
//! the user has no pad set: a device and its bindings are written
//! together, when the device is still the emulator's keyboard default.

use std::path::Path;

use crate::launch::owned::fill::How;
use crate::launch::owned::{ConfigWrite, Fill, Format, Prepare};

/// Whether this machine is a Steam Deck, from its DMI vendor and product.
pub(super) fn is_deck(vendor: &str, product: &str) -> bool {
    vendor.trim() == "Valve" && ["Jupiter", "Galileo"].contains(&product.trim())
}

pub(super) fn on_deck() -> bool {
    let read = |f: &str| std::fs::read_to_string(Path::new("/sys/class/dmi/id").join(f)).unwrap_or_default();
    is_deck(&read("board_vendor"), &read("product_name"))
}

mod data;
use data::{DOLPHIN_GC, DOLPHIN_WII, RPCS3, YUZU};

/// Cemu's first controller: Steam's virtual pad through SDL, Cemu's
/// Wii U GamePad buttons (`VPADController`) from its SDL button numbers
/// (`SDLController`, axes from 38).
fn cemu() -> String {
    const MAP: &[(u8, u8)] = &[
        (1, 1),
        (2, 0),
        (3, 3),
        (4, 2),
        (5, 9),
        (6, 10),
        (7, 42),
        (8, 43),
        (9, 6),
        (10, 4),
        (11, 11),
        (12, 12),
        (13, 13),
        (14, 14),
        (15, 7),
        (16, 8),
        (17, 45),
        (18, 39),
        (19, 44),
        (20, 38),
        (21, 47),
        (22, 41),
        (23, 46),
        (24, 40),
        (25, 8),
    ];
    let range =
        |n: &str| format!("\t\t<{n}>\n\t\t\t<deadzone>0.25</deadzone>\n\t\t\t<range>1</range>\n\t\t</{n}>\n");
    let entries: String = MAP
        .iter()
        .map(|(m, b)| format!("\t\t\t<entry>\n\t\t\t\t<mapping>{m}</mapping>\n\t\t\t\t<button>{b}</button>\n\t\t\t</entry>\n"))
        .collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<emulated_controller>\n\t<type>Wii U GamePad</type>\n\
         \t<controller>\n\t\t<api>SDLController</api>\n\t\t<uuid>0_030079f6de280000ff11000001000000</uuid>\n\
         \t\t<display_name>Steam Virtual Gamepad</display_name>\n\t\t<rumble>1</rumble>\n{}{}{}\
         \t\t<mappings>\n{entries}\t\t</mappings>\n\t</controller>\n</emulated_controller>\n",
        range("axis"),
        range("rotation"),
        range("trigger"),
    )
}

/// Ryujinx's Player1, as Ryubing writes it for an SDL3 gamepad.
const RYUJINX: &str = r#"{
  "left_joycon_stick": {"joystick": "Left", "invert_stick_x": false, "invert_stick_y": false, "rotate90_cw": false, "stick_button": "LeftStick"},
  "right_joycon_stick": {"joystick": "Right", "invert_stick_x": false, "invert_stick_y": false, "rotate90_cw": false, "stick_button": "RightStick"},
  "deadzone_left": 0.1,
  "deadzone_right": 0.1,
  "range_left": 1,
  "range_right": 1,
  "trigger_threshold": 0.5,
  "motion": {"slot": 0, "alt_slot": 0, "mirror_input": false, "dsu_server_host": "127.0.0.1", "dsu_server_port": 26760, "motion_backend": "GamepadDriver", "sensitivity": 100, "gyro_deadzone": 1, "enable_motion": true},
  "rumble": {"strong_rumble": 1, "weak_rumble": 1, "enable_rumble": true, "use_hdrumble": true},
  "led": {"enable_led": false, "turn_off_led": false, "use_rainbow": false, "led_color": 0},
  "left_joycon": {"button_minus": "Back", "button_l": "LeftShoulder", "button_zl": "LeftTrigger", "button_sl": "SingleLeftTrigger0", "button_sr": "SingleRightTrigger0", "dpad_up": "DpadUp", "dpad_down": "DpadDown", "dpad_left": "DpadLeft", "dpad_right": "DpadRight"},
  "right_joycon": {"button_plus": "Start", "button_r": "RightShoulder", "button_zr": "RightTrigger", "button_sl": "SingleLeftTrigger1", "button_sr": "SingleRightTrigger1", "button_x": "Y", "button_b": "A", "button_y": "X", "button_a": "B"},
  "version": 1,
  "backend": "GamepadSDL3",
  "id": "0-00000003-28de-0000-ff11-000001000000",
  "name": "Steam Deck Controller (0)",
  "controller_type": "ProController",
  "player_index": "Player1",
  "enable_dynamic_gamepad_swap": false
}"#;

fn write(path: std::path::PathBuf, format: Format, keys: Vec<(String, String)>) -> ConfigWrite {
    ConfigWrite {
        path,
        format,
        keys,
        remove: Vec::new(),
    }
}

/// `pairs` as `[section]key`s (`prefix` before each key).
fn keyed(section: &str, prefix: &str, pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(k, v)| (format!("{section}{prefix}{k}"), (*v).to_owned()))
        .collect()
}

/// The device and its bindings, when `guard` is unset (or one of `unset`).
fn guarded(w: ConfigWrite, guard: &str, unset: &[&str]) -> Fill {
    Fill {
        guard: Some(guard.to_owned()),
        ..Fill::keys(w, unset)
    }
}

/// The Deck's controller for `emulator` (its settings name), whose own
/// folder is `dir`.
pub(super) fn deck(emulator: &str, dir: &Path, p: &mut Prepare) {
    // Dolphin's keyboard default, before and after it has written the file.
    let dolphin_keyboard = ["XInput2/0/Virtual core pointer", ""];
    match emulator {
        "dolphin" => {
            let config = dir.join("Config");
            p.fill.push(guarded(
                write(
                    config.join("GCPadNew.ini"),
                    Format::Ini,
                    keyed("[GCPad1]", "", DOLPHIN_GC),
                ),
                "[GCPad1]Device",
                &dolphin_keyboard,
            ));
            p.fill.push(guarded(
                write(
                    config.join("WiimoteNew.ini"),
                    Format::Ini,
                    keyed("[Wiimote1]", "", DOLPHIN_WII),
                ),
                "[Wiimote1]Device",
                &dolphin_keyboard,
            ));
        }
        "rpcs3" => {
            let file = dir.join("rpcs3/input_configs/global/Default.yml");
            p.fill.push(guarded(
                write(file, Format::NestedYaml, keyed("", "Player 1 Input/", RPCS3)),
                "Player 1 Input/Handler",
                &["Keyboard", "Null", "\"\""],
            ));
        }
        "cemu" => p.fill.push(Fill {
            how: How::Missing,
            ..Fill::keys(
                write(
                    dir.join("Cemu/controllerProfiles/controller0.xml"),
                    Format::Whole,
                    vec![(String::new(), cemu())],
                ),
                &[],
            )
        }),
        "eden" | "citron" | "yuzu" => {
            let file = dir.join(crate::launch::owned::switch::qt_config(emulator));
            p.fill.push(guarded(
                write(file, Format::QtIni, keyed("[Controls]", "", YUZU)),
                "[Controls]player_0_button_a",
                &[],
            ));
        }
        "ryujinx" => p.fill.push(Fill {
            how: How::RyujinxInput,
            ..Fill::keys(
                write(
                    dir.join("Config.json"),
                    Format::Whole,
                    vec![(String::new(), RYUJINX.to_owned())],
                ),
                &[],
            )
        }),
        _ => {}
    }
}

#[cfg(test)]
mod tests;
