//! The one table of emulators romforge starts (house rule 4): RetroArch and
//! the standalone emulators, how to find each and how to start it.
//!
//! Flags are filled in only once checked, against `--help` on a real
//! install or against the emulator's source; an empty `fullscreen` or
//! `config` means not checked yet, not "has none". Flatpak ids are checked
//! on Flathub (2026-10-19); romforge offers to install them (1.4).

mod known;
mod lookup;
mod retroarch;
use known::emu;
pub use known::{Ability, FlatpakFrom, KnownEmulator};
pub use lookup::{known, runs};
pub use retroarch::{RETROARCH, RETROARCH_FLATPAK};

// Console emulators' flags were read from their source at the release
// named. One with no `config` has no data-folder flag: a portable marker
// or an environment variable instead (milestone 18, 1.3).
pub const KNOWN_EMULATORS: &[KnownEmulator] = &[
    // Rolling release of 2026-10-13 (qthost.cpp). `-nogui` quits when the
    // game ends; no data-folder flag (`portable.txt`).
    emu(
        "duckstation",
        "DuckStation",
        &["duckstation-qt", "duckstation"],
        "org.duckstation.DuckStation",
        &["--", "{rom}"],
        false,
    )
    .can(&[Ability::ImportSetup, Ability::GatherSaves])
    .needs_bios()
    .always(&["-batch"])
    .fullscreen(&["-fullscreen", "-nogui"])
    .windowed(&["-nofullscreen"]),
    // v2.8.2 (QtHost.cpp). `-datapath` keeps its data in `PCSX2/` inside
    // the folder given.
    emu(
        "pcsx2",
        "PCSX2",
        &["pcsx2-qt", "pcsx2"],
        "net.pcsx2.PCSX2",
        &["--", "{rom}"],
        false,
    )
    .can(&[Ability::ImportSetup, Ability::GatherSaves])
    .always(&["-batch"])
    .fullscreen(&["-fullscreen", "-nogui"])
    .windowed(&["-nofullscreen"])
    .needs_bios()
    .config(&["-datapath", "{config}"]),
    // 2609a (CommandLineParse.cpp): no fullscreen flag, a config override
    // instead. `-u` is ignored under Flatpak, which always uses XDG.
    emu(
        "dolphin",
        "Dolphin",
        &["dolphin-emu"],
        "org.DolphinEmu.dolphin-emu",
        &["-b", "-e", "{rom}"],
        false,
    )
    .can(&[Ability::ImportSetup, Ability::GatherSaves, Ability::BackUpSaves])
    // No stop confirmation or analytics question (`-C` sets them for this
    // run only).
    .always(&[
        "-C",
        "Dolphin.Interface.ConfirmStop=False",
        "-C",
        "Dolphin.Analytics.PermissionAsked=True",
    ])
    .fullscreen(&["-C", "Dolphin.Display.Fullscreen=True"])
    .windowed(&["-C", "Dolphin.Display.Fullscreen=False"])
    .config(&["-u", "{config}"])
    // Its Linux release is a Flatpak from its own repository (its download
    // page, 2026-10-25); Flathub's is a community build.
    .flatpak_own(
        "dolphin",
        "https://flatpak.dolphin-emu.org/releases.flatpakrepo",
        "https://flatpak.dolphin-emu.org/releases",
    ),
    // v1.20.4 (NativeApp.cpp). It reads an ISO inside a zip but not a 7z,
    // so archives stay off.
    emu(
        "ppsspp",
        "PPSSPP",
        &["PPSSPPSDL", "ppsspp"],
        "org.ppsspp.PPSSPP",
        &["{rom}"],
        false,
    )
    .can(&[Ability::ImportSetup, Ability::GatherSaves])
    // Its pause menu's Exit and Escape quit PPSSPP, not go to its menu.
    .always(&["--pause-menu-exit", "--escape-exit"])
    .fullscreen(&["--fullscreen"])
    .windowed(&["--windowed"]),
    // v2.7 (cfg/cl.cpp).
    emu(
        "flycast",
        "Flycast",
        &["flycast"],
        "org.flycast.Flycast",
        &["{rom}"],
        false,
    )
    .can(&[Ability::ImportSetup, Ability::GatherSaves])
    .fullscreen(&["-config", "window:fullscreen=yes"])
    .windowed(&["-config", "window:fullscreen=no"])
    // Flathub's isn't its developers'; its releases have an AppImage.
    .flatpak_by_others()
    .official_appimage("flyinghead/flycast", ".AppImage"),
    // 0.10.5 (commandline.c).
    emu(
        "mgba",
        "mGBA",
        &["mgba-qt", "mgba"],
        "io.mgba.mGBA",
        &["{rom}"],
        true,
    )
    .can(&[Ability::ImportSetup, Ability::GatherSaves])
    .fullscreen(&["-f"])
    // Flathub's isn't its developers'; its releases have an AppImage.
    .flatpak_by_others()
    .official_appimage("mgba-emu/mgba", "-appimage-x64.appimage"),
    // 1.1 (CLI.cpp); archives need a build with archive support.
    emu(
        "melonds",
        "melonDS",
        &["melonDS"],
        "net.kuribo64.melonDS",
        &["{rom}"],
        true,
    )
    .can(&[Ability::GatherSaves])
    .fullscreen(&["-f"]),
    // v0.8.137 (vl.c, xemu.c).
    emu(
        "xemu",
        "xemu",
        &["xemu"],
        "app.xemu.xemu",
        &["-dvd_path", "{rom}"],
        false,
    )
    .can(&[Ability::ImportSetup, Ability::MoveData, Ability::BackUpSaves])
    .needs_bios()
    .fullscreen(&["-full-screen"])
    .config(&["-config_path", "{config}/xemu.toml"]),
    // v0.0.43 (rpcs3.cpp): `--fullscreen` works only with `--no-gui`.
    emu(
        "rpcs3",
        "RPCS3",
        &["rpcs3"],
        "net.rpcs3.RPCS3",
        &["--no-gui", "{rom}"],
        false,
    )
    .can(&[Ability::ImportSetup, Ability::MoveData, Ability::BackUpSaves])
    .fullscreen(&["--fullscreen"])
    // Its developers don't make or support a Flatpak (Flathub's asks on
    // every start whether to run an "unofficial build",
    // `gui_application.cpp`): their AppImage only.
    .flatpak_by_others()
    .official_appimage("RPCS3/rpcs3-binaries-linux", "_linux64.AppImage"),
    // 1.32.1: any setting is a flag; its folder is `MEDNAFEN_HOME`. Not on
    // Flathub (checked 2026-10-19).
    emu("mednafen", "Mednafen", &["mednafen"], "", &["{rom}"], true)
        .can(&[Ability::ImportSetup, Ability::GatherSaves])
        .no_flatpak()
        .fullscreen(&["-video.fs", "1"])
        .windowed(&["-video.fs", "0"]),
    // v2.6 (LaunchSettings.cpp); `-m` moves only the MLC folder.
    emu(
        "cemu",
        "Cemu",
        &["cemu", "Cemu"],
        "info.cemu.Cemu",
        &["-g", "{rom}"],
        false,
    )
    .can(&[Ability::ImportSetup, Ability::MoveData, Ability::BackUpSaves])
    .fullscreen(&["-f"])
    // A bool with an implicit value: false must be given with `=`.
    .windowed(&["--fullscreen=false"]),
    // Nintendo Switch (milestone 22), read in each one's source on
    // 2026-12-17. None of them opens NSZ or XCZ. The yuzu line (Eden
    // v0.2.1 `main_window.cpp`, Citron 2026-04-27 and yuzu mainline-0-1734
    // `main.cpp`): `-f` fullscreen, `-g <file>` the game (yuzu and Citron
    // take a bare path only when it is the one argument), no data-folder
    // flag: XDG's folders (`owned/switch.rs`).
    emu(
        "eden",
        "Eden",
        &["eden"],
        "dev.eden_emu.eden",
        &["-g", "{rom}"],
        false,
    )
    .can(&[Ability::ImportSetup])
    .appimage("eden")
    .fullscreen(&["-f"])
    .cannot_open(&["nsz", "xcz"]),
    // No Flatpak; its AppImages are `citron_*` and `Citron-linux-*`.
    emu("citron", "Citron", &["citron"], "", &["-g", "{rom}"], false)
        .can(&[Ability::ImportSetup])
        .no_flatpak()
        .appimage("citron")
        .fullscreen(&["-f"])
        .cannot_open(&["nsz", "xcz"]),
    // Ryubing 1.4.0 (`CommandLineState.cs`): `-r` its data folder (must
    // exist), `-f`, the game last (`-g` is the graphics backend); Ryujinx's
    // last build reads Ryubing's `--hide-updates` as a path, then the game.
    emu(
        "ryujinx",
        "Ryujinx",
        &["Ryujinx", "ryujinx"],
        "app.ryujinx.Ryujinx",
        &["{rom}"],
        false,
    )
    .can(&[Ability::ImportSetup])
    .appimage("ryujinx")
    .always(&["--hide-updates"])
    .fullscreen(&["-f"])
    .config(&["-r", "{config}"])
    .cannot_open(&["nsz", "xcz"]),
    // yuzu's last build, discontinued (mainline-0-1734).
    emu(
        "yuzu",
        "yuzu",
        &["yuzu"],
        "org.yuzu_emu.yuzu",
        &["-g", "{rom}"],
        false,
    )
    .can(&[Ability::ImportSetup])
    .appimage("yuzu")
    .fullscreen(&["-f"])
    .cannot_open(&["nsz", "xcz"])
    .discontinued("mainline-0-1734 (2024-03-04)"),
    // 2126.2 (citra_qt.cpp): the game is the last argument, `-f` full
    // screen; a CIA is installed (`-i`, `launch/cia.rs`), never started:
    // Play starts the installed program. Decrypted games only.
    emu(
        "azahar",
        "Azahar",
        &["azahar", "azahar-qt"],
        "org.azahar_emu.Azahar",
        &["{rom}"],
        false,
    )
    .can(&[Ability::ImportSetup, Ability::MoveData, Ability::BackUpSaves])
    .fullscreen(&["-f"])
    .windowed(&["-w"]),
    // Azahar's predecessors, discontinued; both play encrypted games with
    // `aes_keys.txt` (Azahar removed that in dc1ebb63, 2025-02-27), and
    // neither reads Z3DS. Lime3DS 2119.1 (lime3ds-archive, lime_qt.cpp):
    // one `lime3ds` program, the game last, `-f`.
    emu(
        "lime3ds",
        "Lime3DS",
        &["lime3ds"],
        "io.github.lime3ds.Lime3DS",
        &["{rom}"],
        false,
    )
    .can(&[Ability::ImportSetup, Ability::MoveData, Ability::BackUpSaves])
    .fullscreen(&["-f"])
    .cannot_open(&["zcci", "zcia", "zcxi", "z3dsx"])
    .discontinued("2119.1 (2024-11-09)"),
    // Citra's last build (2024-03-04; its repository was taken down, read
    // from citra-mirror/citra, main.cpp): `citra-qt -f -g <file>`. Its
    // files are Lime3DS's (RetroBIOS's `citra` is the core's layout).
    emu(
        "citra",
        "Citra",
        &["citra-qt"],
        "org.citra_emu.citra",
        &["-g", "{rom}"],
        false,
    )
    .can(&[Ability::ImportSetup, Ability::MoveData, Ability::BackUpSaves])
    .appimage("citra-qt")
    .fullscreen(&["-f"])
    .cannot_open(&["zcci", "zcia", "zcxi", "z3dsx"])
    .discontinued("its last build (2024-03-04)")
    .firmware("lime3ds"),
    // A folder is mounted as C:, a program run from its folder; images
    // and archives need the core. Checked with `--help` (0.83).
    emu(
        "dosbox-staging",
        "DOSBox Staging",
        &["dosbox-staging", "dosbox"],
        "io.github.dosbox-staging",
        &["{rom}"],
        false,
    )
    .can(&[Ability::ImportSetup])
    .fullscreen(&["--fullscreen"])
    .windowed(&["--set", "fullscreen=false"])
    .config(&["--noprimaryconf", "--conf", "{config}/dosbox-staging.conf"])
    // 0.83's `[mt32] romdir`, `[soundcanvas] soundcanvas_rom_dir` and
    // `[fluidsynth] soundfont_dir`, by `--set`.
    .bios(&[
        "--set",
        "romdir={bios}/mt32-roms",
        "--set",
        "soundcanvas_rom_dir={bios}/soundcanvas-roms",
        "--set",
        "soundfont_dir={bios}/soundfonts",
    ]),
    // Checked with `-help` (2026.10.01).
    emu(
        "dosbox-x",
        "DOSBox-X",
        &["dosbox-x"],
        "com.dosbox_x.DOSBox-X",
        &["{rom}"],
        false,
    )
    .can(&[Ability::ImportSetup])
    .fullscreen(&["-fullscreen"])
    .config(&["-conf", "{config}/dosbox-x.conf"])
    // `[midi] mt32.romdir` (dosbox-x.reference.conf), by `-set`.
    .bios(&["-set", "midi mt32.romdir={bios}"]),
    // ScummVM finds the game in the folder itself. Checked with `--help`
    // (2026.3.0).
    emu(
        "scummvm",
        "ScummVM",
        &["scummvm"],
        "org.scummvm.ScummVM",
        &["--path={rom}", "--auto-detect"],
        false,
    )
    .can(&[Ability::ImportSetup, Ability::GatherSaves])
    .fullscreen(&["-f"])
    .windowed(&["--no-fullscreen"])
    .config(&["--config={config}/scummvm.ini"])
    // Engine data (`--extrapath`), laid out as RetroBIOS gives it.
    .bios(&["--extrapath={bios}/scummvm/extra"]),
    // Arcade sets by name, from the folder holding them (and their parents
    // and BIOS sets). Fullscreen is MAME's default; `-nowindow` overrides
    // an ini that says otherwise. Checked with `-showconfig` (0.289).
    emu(
        "mame",
        "MAME",
        &["mame"],
        "org.mamedev.MAME",
        &["-rompath", "{dir}", "{set}"],
        true,
    )
    .can(&[Ability::ImportSetup])
    // No game-info screen waiting for a key.
    .always(&["-skip_gameinfo"])
    .fullscreen(&["-nowindow"])
    .windowed(&["-window"])
    .config(&["-inipath", "{config}"])
    // MAME makes only Windows builds (mamedev.org, 0.289). The Linux
    // build most used is Flathub's (1.09 million installs, 2026-10-25):
    // the fallback after a MAME of your own (your distribution's).
    .flatpak_fallback(),
    // MAME needs the machine's own ROM set in its rompath: `Bios/mame/`.
    emu(
        "mame-fm7",
        "MAME: FM-7",
        &["mame"],
        "org.mamedev.MAME",
        &["fm7", "-flop1", "{rom}"],
        false,
    )
    .appimage("mame")
    .flatpak_fallback()
    .shares("mame")
    .machine("fm7")
    // No game-info screen waiting for a key.
    .always(&["-skip_gameinfo"])
    .fullscreen(&["-nowindow"])
    .windowed(&["-window"])
    .config(&["-inipath", "{config}"])
    .bios(&["-rompath", "{bios}"]),
    emu(
        "mame-fmtowns",
        "MAME: FM Towns",
        &["mame"],
        "org.mamedev.MAME",
        &["fmtowns", "-cdrom", "{rom}"],
        false,
    )
    .appimage("mame")
    .flatpak_fallback()
    .shares("mame")
    .machine("fmtowns")
    // No game-info screen waiting for a key.
    .always(&["-skip_gameinfo"])
    .fullscreen(&["-nowindow"])
    .windowed(&["-window"])
    .config(&["-inipath", "{config}"])
    .bios(&["-rompath", "{bios}"]),
];
