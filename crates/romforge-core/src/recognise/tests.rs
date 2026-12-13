use std::io::Write as _;

use super::*;
use crate::job::Cancel;

fn of(c: Clues) -> Option<(&'static str, How)> {
    system_of(&c).map(|(s, h)| (s.key, h))
}

fn named(name: &str) -> Clues<'_> {
    Clues {
        name,
        ..Default::default()
    }
}

#[test]
fn an_extension_one_system_uses_says_it() {
    assert_eq!(of(named("Game.sfc")), Some(("SNES", How::Extension)));
    assert_eq!(of(named("GAME.GBA")), Some(("Game Boy Advance", How::Extension)));
    assert_eq!(of(named("readme")), None);
    // `.bin` is many systems': nothing singles one out.
    assert_eq!(of(named("Game.bin")), None);
}

#[test]
fn a_game_header_wins_and_the_extension_tells_apart_its_systems() {
    let gb = |name| Clues {
        name,
        id_kind: Some("gb"),
        ..Default::default()
    };
    assert_eq!(of(gb("x.gbc")), Some(("Game Boy Color", How::GameHeader)));
    assert_eq!(of(gb("x.gb")), Some(("Game Boy", How::GameHeader)));
    // The header says Game Boy or Color; the extension neither.
    assert_eq!(of(gb("x.bin")), None);
    let ps2 = Clues {
        name: "x.iso",
        id_kind: Some("ps2"),
        ..Default::default()
    };
    assert_eq!(of(ps2), Some(("PlayStation 2", How::GameHeader)));
    // A Mega Drive header on a `.bin`: Genesis, not 32X.
    let md = Clues {
        name: "x.bin",
        id_kind: Some("md"),
        ..Default::default()
    };
    assert_eq!(of(md), Some(("Genesis", How::GameHeader)));
}

#[test]
fn a_copier_header_s_magic_says_it_its_size_only_narrows() {
    let ines = Clues {
        name: "x.bin",
        header_kind: Some("ines"),
        ..Default::default()
    };
    assert_eq!(of(ines), Some(("NES", How::CopierHeader)));
    // Size-only: a `.bin` is no SNES file by it (SNES has no `.bin`).
    let sized = Clues {
        name: "x.bin",
        header_kind: Some("snes-copier"),
        ..Default::default()
    };
    assert_eq!(of(sized), None);
}

#[test]
fn a_folder_s_name_or_scope_picks_among_an_extension_s_systems() {
    let in_folder = |folders| Clues {
        name: "Track 01.bin",
        folders,
        ..Default::default()
    };
    assert_eq!(
        of(in_folder(vec!["Crash", "PSX"])),
        Some(("PlayStation", How::FolderName))
    );
    assert_eq!(
        of(in_folder(vec!["Sega Saturn"])),
        Some(("Saturn", How::FolderName))
    );
    assert_eq!(of(in_folder(vec!["Games", "roms"])), None);
    // A folder name never overrules the extension.
    let sfc = Clues {
        name: "x.sfc",
        folders: vec!["PSX"],
        ..Default::default()
    };
    assert_eq!(of(sfc), Some(("SNES", How::Extension)));
    let saturn = systems::by_key("Saturn").unwrap().id;
    let scoped = Clues {
        name: "x.cue",
        scope: Some(saturn),
        ..Default::default()
    };
    assert_eq!(of(scoped), Some(("Saturn", How::FolderScope)));
    // A scope the extension doesn't fit is no evidence.
    let odd = Clues {
        name: "x.gdi",
        scope: Some(saturn),
        ..Default::default()
    };
    assert_eq!(of(odd), Some(("Dreamcast", How::Extension)));
}

#[test]
fn a_folder_is_recognised_without_hashing() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    std::fs::write(p.join("a.sfc"), [0u8; 64]).unwrap();
    std::fs::write(p.join("b.sfc"), [0u8; 64]).unwrap();
    let mut nes = b"NES\x1a".to_vec();
    nes.resize(16 + 1024, 0);
    std::fs::write(p.join("c.bin"), &nes).unwrap();
    std::fs::create_dir(p.join("PSX")).unwrap();
    std::fs::write(p.join("PSX/d.cue"), "FILE \"d.bin\" BINARY").unwrap();
    std::fs::write(p.join("mystery.iso"), [0u8; 64]).unwrap();
    std::fs::write(p.join("notes.txt"), "not a rom").unwrap();
    let mut zip = zip::ZipWriter::new(std::fs::File::create(p.join("pack.zip")).unwrap());
    zip.start_file("e.gba", zip::write::SimpleFileOptions::default())
        .unwrap();
    zip.write_all(&[0u8; 32]).unwrap();
    zip.finish().unwrap();

    let mut seen = 0;
    let r = folder(p, &Cancel::default(), |n| seen = n).unwrap();
    let got: Vec<(&str, usize)> = r.systems.iter().map(|s| (s.key, s.files)).collect();
    assert_eq!(
        got,
        [
            ("SNES", 2),
            ("NES", 1),
            ("Game Boy Advance", 1),
            ("PlayStation", 1)
        ]
    );
    assert_eq!((r.files, r.unrecognised, seen), (6, 1, 6));
    assert_eq!(r.unrecognised_exts, [("iso".to_owned(), 1)]);
    assert_eq!(
        r.downloadable(),
        ["SNES", "NES", "Game Boy Advance", "PlayStation"]
    );
}
