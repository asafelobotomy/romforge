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
//! Two of them need no Deck: under Steam Input every Linux machine's pad
//! (another handheld's under Bazzite, ChimeraOS or SteamOS, a desktop's
//! in Big Picture) is the same virtual pad, so RPCS3's evdev name is the
//! same, and Dolphin's SDL name is the one Steam tells SDL, slot 0 of the
//! file `SteamVirtualGamepadInfo` names (SDL's
//! `SDL_steam_virtual_gamepad.c`). Cemu, Eden/Citron/yuzu and Ryujinx
//! name the pad by an SDL GUID, and that is Steam's virtual pad's too,
//! not the Deck's: SDL builds it from the evdev device (bus 3, vendor
//! 28de, product 11ff, version 1, and for Cemu the CRC-16 of the evdev
//! name "Microsoft X-Box 360 pad 0", f679; yuzu and Ryujinx zero the
//! CRC), never from Steam's file (SDL2's `linux/SDL_sysjoystick.c`,
//! yuzu's `sdl_driver.cpp` `GetGUID`). So they get it on a Steam Deck
//! (DMI: Valve's Jupiter or Galileo), and wherever Steam's first virtual
//! pad has exactly that version and name ([`STEAM_PAD_0`]). Always only where the
//! user has no pad set: a device and its bindings are written together,
//! when the device is still the emulator's keyboard default.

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

/// What is known of the pad a game will get.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct Seen {
    /// This is a Steam Deck.
    pub deck: bool,
    /// Steam Input's virtual pad is there (`/proc/bus/input/devices`).
    pub steam_pad: bool,
    /// Its first is the very device the GUIDs below were taken from.
    pub steam_pad_0: bool,
    /// The name SDL gives the first pad, from Steam's own file.
    pub sdl_name: Option<String>,
}

impl Seen {
    pub(super) fn now() -> Self {
        let devices = std::fs::read_to_string("/proc/bus/input/devices").unwrap_or_default();
        let info = std::env::var_os("SteamVirtualGamepadInfo")
            .and_then(|f| std::fs::read_to_string(f).ok())
            .unwrap_or_default();
        Seen {
            deck: on_deck(),
            steam_pad: steam_pad(&devices),
            steam_pad_0: steam_pad_0(&devices),
            sdl_name: slot0_name(&info),
        }
    }

    /// Anything to write at all.
    pub(super) fn any(&self) -> bool {
        self.deck || self.steam_pad
    }

    /// Dolphin's device: Steam's name for the pad, else the Deck's own.
    fn dolphin(&self) -> Option<String> {
        let name = self
            .sdl_name
            .clone()
            .filter(|_| self.steam_pad)
            .or_else(|| self.deck.then(|| "Steam Deck Controller".to_owned()))?;
        Some(format!("SDL/0/{name}"))
    }
}

/// Whether Steam Input's virtual pad (vendor 28de, product 11ff, named
/// "Microsoft X-Box 360 pad N") is among `devices`, the text of
/// `/proc/bus/input/devices`.
pub(super) fn steam_pad(devices: &str) -> bool {
    let (vendor, product) = crate::controller::STEAM_PAD;
    let (vendor, product) = (format!("Vendor={vendor:04x}"), format!("Product={product:04x}"));
    devices
        .lines()
        .any(|l| l.starts_with("I:") && l.contains(&vendor) && l.contains(&product))
}

/// Steam's first virtual pad's evdev version and name, as the GUIDs in
/// Cemu's, the yuzu line's and Ryujinx's bindings hold them.
pub(super) const STEAM_PAD_0: (&str, &str) = ("Version=0001", "N: Name=\"Microsoft X-Box 360 pad 0\"");

/// Whether `devices` has Steam's first virtual pad with [`STEAM_PAD_0`]'s
/// version and name.
pub(super) fn steam_pad_0(devices: &str) -> bool {
    devices.split("\n\n").any(|block| {
        steam_pad(block) && block.contains(STEAM_PAD_0.0) && block.lines().any(|l| l.trim() == STEAM_PAD_0.1)
    })
}

/// The `name` of `[slot 0]` in Steam's `SteamVirtualGamepadInfo` file,
/// read as SDL reads it (`SDL_steam_virtual_gamepad.c`), so it is the
/// name SDL reports: a header is `sscanf("[slot %d]")` (lower case; any
/// other line opening with `[` is no header), a key is exactly `name`,
/// its value is taken as it is, and a later `name` wins.
pub(super) fn slot0_name(info: &str) -> Option<String> {
    let mut slot = None;
    let mut name = None;
    for line in info.split(['\r', '\n']) {
        if let Some(n) = slot_header(line) {
            if slot == Some(0) {
                break;
            }
            slot = Some(n);
        } else if slot == Some(0)
            && let Some(v) = line.strip_prefix("name=")
        {
            name = Some(v.to_owned());
        }
    }
    name.filter(|n| !n.is_empty())
}

/// The number in a `[slot N]` header as C's `sscanf("[slot %d]")` reads it:
/// white space where the pattern has a space, an optional sign, digits.
fn slot_header(line: &str) -> Option<i64> {
    let rest = line.strip_prefix("[slot")?.trim_start();
    let end = rest
        .char_indices()
        .find(|&(i, c)| !(c.is_ascii_digit() || (i == 0 && (c == '-' || c == '+'))))
        .map_or(rest.len(), |(i, _)| i);
    rest[..end].parse().ok()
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

/// Ryujinx's Player1, named as SDL names the pad here (Ryujinx finds the
/// pad by its `id`; the name is what it shows).
fn ryujinx(seen: &Seen) -> String {
    match seen.sdl_name.as_deref().filter(|_| seen.steam_pad) {
        Some(name) => RYUJINX.replace(
            "\"Steam Deck Controller (0)\"",
            &serde_json::to_string(&format!("{name} (0)")).unwrap_or_default(),
        ),
        None => RYUJINX.to_owned(),
    }
}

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

/// `pairs` with Dolphin's `Device` set to `device`.
fn dolphin_keys(section: &str, pairs: &[(&str, &str)], device: &str) -> Vec<(String, String)> {
    let mut keys = keyed(section, "", pairs);
    for (k, v) in &mut keys {
        if k.ends_with("]Device") {
            device.clone_into(v);
        }
    }
    keys
}

/// The pad `seen` for `emulator` (its settings name), whose own folder is
/// `dir`.
pub(super) fn deck(emulator: &str, dir: &Path, seen: &Seen, p: &mut Prepare) {
    // Dolphin's keyboard default, before and after it has written the file.
    let dolphin_keyboard = ["XInput2/0/Virtual core pointer", ""];
    match emulator {
        "dolphin" => {
            let Some(device) = seen.dolphin() else {
                return;
            };
            let config = dir.join("Config");
            p.fill.push(guarded(
                write(
                    config.join("GCPadNew.ini"),
                    Format::Ini,
                    dolphin_keys("[GCPad1]", DOLPHIN_GC, &device),
                ),
                "[GCPad1]Device",
                &dolphin_keyboard,
            ));
            p.fill.push(guarded(
                write(
                    config.join("WiimoteNew.ini"),
                    Format::Ini,
                    dolphin_keys("[Wiimote1]", DOLPHIN_WII, &device),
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
        _ if !(seen.deck || seen.steam_pad_0) => {}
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
                    vec![(String::new(), ryujinx(seen))],
                ),
                &[],
            )
        }),
        _ => {}
    }
}

#[cfg(test)]
mod tests;
