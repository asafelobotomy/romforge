//! The language the emulated console says it is set to, which games on it
//! follow, and which controller plays as player 1. Each emulator numbers
//! the languages its own way. Read in the source of: RetroArch 1.22.2
//! (`user_language`, libretro.h's `retro_language`; `tasks/task_autodetect.c`
//! for a player's reserved controller), Dolphin 2609a (GameCube only: the
//! Wii's is in its SYSCONF), PPSSPP 1.20.4, Flycast 2.7, melonDS 1.1,
//! RPCS3 0.0.43 and Cemu 2.6.

use super::files::*;
use super::{Key, Kind, Setting, Words, choice};

const LANGUAGES: &[(&str, &str)] = &[
    ("en", "English"),
    ("ja", "Japanese"),
    ("fr", "French"),
    ("de", "German"),
    ("es", "Spanish"),
    ("it", "Italian"),
    ("nl", "Dutch"),
    ("pt", "Portuguese"),
    ("ru", "Russian"),
    ("ko", "Korean"),
    ("zh-hant", "Chinese (traditional)"),
    ("zh-hans", "Chinese (simplified)"),
];

const fn map(pairs: &'static [(&'static str, &'static str)]) -> Words {
    Words::Map(pairs)
}

const LANGUAGE: &[Key] = &[
    k_ra(
        "user_language",
        map(&[
            ("en", "0"),
            ("ja", "1"),
            ("fr", "2"),
            ("es", "3"),
            ("de", "4"),
            ("it", "5"),
            ("nl", "6"),
            ("pt", "8"),
            ("ru", "9"),
            ("ko", "10"),
            ("zh-hant", "11"),
            ("zh-hans", "12"),
        ]),
    ),
    ini(
        "dolphin",
        DOLPHIN,
        "[Core]SelectedLanguage",
        map(&[
            ("en", "0"),
            ("de", "1"),
            ("fr", "2"),
            ("es", "3"),
            ("it", "4"),
            ("nl", "5"),
        ]),
    ),
    ini(
        "ppsspp",
        PPSSPP,
        "[SystemParam]GameLanguage",
        map(&[
            ("ja", "0"),
            ("en", "1"),
            ("fr", "2"),
            ("es", "3"),
            ("de", "4"),
            ("it", "5"),
            ("nl", "6"),
            ("pt", "7"),
            ("ru", "8"),
            ("ko", "9"),
            ("zh-hant", "10"),
            ("zh-hans", "11"),
        ]),
    ),
    ini(
        "flycast",
        FLYCAST,
        "[config]Dreamcast.Language",
        map(&[
            ("ja", "0"),
            ("en", "1"),
            ("de", "2"),
            ("fr", "3"),
            ("es", "4"),
            ("it", "5"),
        ]),
    ),
    // Used as it is without a firmware file of your own; with one, melonDS
    // follows the file unless its "override firmware settings" is on.
    toml(
        "melonds",
        MELONDS,
        "[Instance0.Firmware]Language",
        map(&[
            ("ja", "0"),
            ("en", "1"),
            ("fr", "2"),
            ("de", "3"),
            ("it", "4"),
            ("es", "5"),
        ]),
    ),
    rpcs3(
        "System/Language",
        map(&[
            ("ja", "Japanese"),
            ("en", "English (US)"),
            ("fr", "French"),
            ("es", "Spanish"),
            ("de", "German"),
            ("it", "Italian"),
            ("nl", "Dutch"),
            ("pt", "Portuguese (Portugal)"),
            ("ru", "Russian"),
            ("ko", "Korean"),
            ("zh-hant", "Chinese (Traditional)"),
            ("zh-hans", "Chinese (Simplified)"),
        ]),
    ),
    cemu(
        "console_language",
        map(&[
            ("ja", "0"),
            ("en", "1"),
            ("fr", "2"),
            ("de", "3"),
            ("it", "4"),
            ("es", "5"),
            ("zh-hans", "6"),
            ("ko", "7"),
            ("nl", "8"),
            ("pt", "9"),
            ("ru", "10"),
            ("zh-hant", "11"),
        ]),
    ),
];

const fn k_ra(key: &'static str, w: Words) -> Key {
    super::k("retroarch", RETROARCH, key, crate::launch::Format::RetroArch, w)
}

pub(super) const CONSOLE: &[Setting] = &[
    choice(
        "language",
        "Console language",
        "The language each emulated console is set to; games that have it use it (RetroArch's own menus too). An emulator without your language keeps its own setting. Not every emulator has one (a PlayStation's is in its BIOS).",
        LANGUAGES,
        LANGUAGE,
    ),
    Setting {
        key: "bezel",
        label: "Frame around the picture",
        hint: "Fill the bars beside a 4:3 or handheld picture on a wide screen with a plain dark frame (a bezel) of romforge's own. RetroArch's consoles and handhelds; consoles are held at 4:3 while it is on. Another bezel pack: set it as RetroArch's overlay (input_overlay) under All settings, and this setting shows yours in place of romforge's.",
        kind: Kind::Bool,
        global: false,
        default: "false",
        choices: &[],
        keys: &[k_ra(super::super::super::launch::bezel::ENABLE, super::files::TF)],
    },
    Setting {
        key: "player1",
        label: "Player 1's controller",
        hint: "The controller that plays as player 1 whenever it is connected, whichever was plugged in first. Started from Steam, every controller is Steam's own, so set the order in Steam instead.",
        kind: Kind::Pad,
        global: false,
        default: "",
        choices: &[],
        keys: &[
            ra("input_player1_reserved_device"),
            // 1: preferred (the player still goes to another pad without it).
            k_ra("input_player1_device_reservation_type", Words::Set("1")),
        ],
    },
];
