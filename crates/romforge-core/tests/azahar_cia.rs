//! Milestone 24: Install into Azahar for a 3DS CIA, and Play starting the
//! installed program afterwards (a stand-in Azahar).
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use romforge_core::Library;
use romforge_core::launch::{Env, install_cia};

/// A decrypted CIA's header and TMD: `title_id`, content 0 is `boot`.
fn cia(path: &Path, title_id: u64, boot: u32) {
    let tmd = 0x2040 + 0xA00 + 0x380;
    let mut b = vec![0u8; tmd + 0xB04 + 0x30];
    b[0..4].copy_from_slice(&0x2020u32.to_le_bytes());
    b[8..12].copy_from_slice(&0xA00u32.to_le_bytes());
    b[12..16].copy_from_slice(&0x350u32.to_le_bytes());
    b[16..20].copy_from_slice(&0xB34u32.to_le_bytes());
    b[tmd..tmd + 4].copy_from_slice(&0x0001_0004u32.to_be_bytes());
    let header = tmd + 0x140;
    b[header + 0x4C..header + 0x54].copy_from_slice(&title_id.to_be_bytes());
    b[header + 0x9E..header + 0xA0].copy_from_slice(&1u16.to_be_bytes());
    b[tmd + 0xB04..tmd + 0xB08].copy_from_slice(&boot.to_be_bytes());
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, b).unwrap();
}

#[test]
fn a_cia_is_installed_into_azahar_then_played_from_its_sd_card() {
    let t = tempfile::tempdir().unwrap();
    let bin = t.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let home = romforge_core::home::Home::create(&t.path().join("parent")).unwrap();
    let env = Env {
        path: vec![bin.clone()],
        home: Some(home.clone()),
        ..Default::default()
    };
    let game = t.path().join("games/Game (USA).cia");
    cia(&game, 0x0004_0000_0016_6F00, 2);

    // Not installed yet: Play says what to do.
    let lib = Library::open_in_memory().unwrap();
    let fake = |body: &str| {
        std::fs::write(bin.join("azahar"), format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(bin.join("azahar"), std::fs::Permissions::from_mode(0o755)).unwrap();
    };
    fake("exit 0");
    let err = lib
        .launch_plan(&env, &game.to_string_lossy(), None)
        .unwrap_err()
        .to_string();
    assert!(err.contains("Install into Azahar"), "{err}");

    // Azahar refusing an encrypted CIA (exit 5 + 2) is said in words.
    fake("exit 7");
    let err = install_cia(&env, &game).unwrap_err().to_string();
    assert!(err.contains("encrypted"), "{err}");

    // A stand-in that installs where romforge's config sends it: content 0
    // into the SD card its qt-config.ini names.
    fake(
        r#"[ "$1" = -i ] || exit 9
[ -f "$2" ] || exit 4
sd=$(sed -n 's/^sdmc_directory *= *//p' "$XDG_CONFIG_HOME/azahar-emu/qt-config.ini")
z=00000000000000000000000000000000
d="$sd/Nintendo 3DS/$z/$z/title/00040000/00166f00/content"
mkdir -p "$d" && touch "$d/00000002.app""#,
    );
    let done = install_cia(&env, &game).unwrap();
    assert_eq!(done.title_id.as_deref(), Some("0004000000166F00"));
    let app = done.app.expect("the installed program");
    assert!(app.starts_with(home.saves()), "{}", app.display());
    assert!(app.ends_with("00166f00/content/00000002.app"));

    // Play on the CIA now starts the installed program.
    let spec = lib.launch_plan(&env, &game.to_string_lossy(), None).unwrap();
    assert_eq!(spec.emulator, "azahar");
    assert_eq!(
        spec.args.last().map(String::as_str),
        Some(&*app.to_string_lossy())
    );

    // Not a CIA: refused before Azahar runs.
    let card = t.path().join("games/Game.3ds");
    std::fs::write(&card, b"x").unwrap();
    assert!(
        install_cia(&env, &card)
            .unwrap_err()
            .to_string()
            .contains("isn't a CIA")
    );
}
