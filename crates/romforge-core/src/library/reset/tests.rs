use super::*;
use crate::home::Home;

fn count(lib: &Library, sql: &str) -> i64 {
    lib.conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

/// A library in a RomForge folder, with a game in Games/ and one outside,
/// a DAT, a BIOS, a save, a setting and some metadata.
fn filled() -> (tempfile::TempDir, Home, Library) {
    let t = tempfile::tempdir().unwrap();
    let home = Home::create(t.path()).unwrap();
    let mut lib = Library::open(home.db()).unwrap();
    let dat = r#"<datafile><header><name>Nintendo - Game Boy</name></header>
        <game name="G"><rom name="G.gb" size="4" crc="00000001" sha1="0000000000000000000000000000000000000001"/></game>
        </datafile>"#;
    lib.import_dat_bytes(dat.as_bytes(), "gb.dat", None).unwrap();
    std::fs::create_dir_all(home.games().join("Game Boy")).unwrap();
    std::fs::write(home.games().join("Game Boy/G.zip"), "rom!").unwrap();
    std::fs::create_dir_all(home.bios().join("RetroArch")).unwrap();
    std::fs::write(home.bios().join("RetroArch/bios.bin"), "bios").unwrap();
    std::fs::create_dir_all(home.saves().join("GB")).unwrap();
    std::fs::write(home.saves().join("GB/G.srm"), "save").unwrap();
    std::fs::create_dir_all(home.media().join("GB/box")).unwrap();
    std::fs::write(home.media().join("GB/box/G.png"), "png").unwrap();
    std::fs::create_dir_all(home.databases()).unwrap();
    std::fs::write(home.databases().join("openvgdb.sqlite"), "db").unwrap();
    let games = home.games().display().to_string();
    for (root, path) in [
        (&games, format!("{games}/Game Boy/G.zip")),
        (&"/elsewhere".to_owned(), "/elsewhere/H.gb".into()),
    ] {
        lib.conn
            .execute(
                "INSERT INTO scan_roots (path, scanned_at) VALUES (?1, 'now')",
                [root],
            )
            .unwrap();
        lib.conn
            .execute(
                "INSERT INTO files (root_id, path, size, crc32, md5, sha1, scanned_at)
                 VALUES (last_insert_rowid(), ?1, 4, 'x', 'x', 'x', 'now')",
                [path],
            )
            .unwrap();
    }
    let mut s = lib.settings().unwrap();
    s.video_snaps = true;
    s.regions = vec!["Japan".into()];
    lib.save_settings(&s).unwrap();
    lib.conn
        .execute_batch(
            "INSERT INTO settings (key, value) VALUES ('emu.global.x', '1'), ('list:scummvm', 'kept');
             INSERT INTO meta_checked (system_id, title, checked_at) VALUES (1, 'G', 'now');
             INSERT INTO game_meta (system_id, title, field, value, source) VALUES (1, 'G', 'year', '1990', 'x');",
        )
        .unwrap();
    (t, home, lib)
}

#[test]
fn preview_counts_and_reads_only() {
    let (_t, home, lib) = filled();
    let info = lib.reset_preview().unwrap();
    let of = |p: Part| info.iter().find(|i| i.part == p).unwrap().clone();
    assert!(info.iter().all(|i| i.available));
    assert_eq!(of(Part::Library).items, 2);
    assert_eq!(of(Part::Dats).items, 1);
    assert_eq!(of(Part::Games).items, 1);
    assert_eq!(of(Part::Games).bytes, 4);
    assert_eq!(of(Part::Bios).items, 1);
    assert_eq!(of(Part::Metadata).items, 1);
    assert!(of(Part::Settings).items >= 3);
    assert!(home.games().join("Game Boy/G.zip").is_file(), "nothing went");
}

#[test]
fn each_part_takes_only_its_own() {
    let (_t, home, mut lib) = filled();
    let done = lib.reset(&[Part::Games, Part::Bios]).unwrap();
    assert!(done.iter().all(|d| d.error.is_none()), "{done:?}");
    assert!(home.games().is_dir() && !home.games().join("Game Boy").exists());
    assert!(home.bios().join("RetroArch").is_dir(), "BIOS folders stay");
    assert!(!home.bios().join("RetroArch/bios.bin").exists());
    // The game in Games/ is forgotten; the one elsewhere and everything else stay.
    assert_eq!(count(&lib, "SELECT count(*) FROM files"), 1);
    assert_eq!(count(&lib, "SELECT count(*) FROM dats"), 1);
    assert!(home.saves().join("GB/G.srm").is_file());
    assert!(home.media().join("GB/box/G.png").is_file());
    assert!(lib.settings().unwrap().video_snaps);
}

#[test]
fn settings_go_back_to_defaults_and_bookkeeping_stays() {
    let (_t, _home, mut lib) = filled();
    lib.reset(&[Part::Settings]).unwrap();
    let fresh = Library::open_in_memory().unwrap().settings().unwrap();
    assert_eq!(lib.settings().unwrap(), fresh);
    assert_eq!(
        count(&lib, "SELECT count(*) FROM settings WHERE key LIKE 'emu.%'"),
        0
    );
    assert_eq!(
        count(&lib, "SELECT count(*) FROM settings WHERE key = 'list:scummvm'"),
        1
    );
}

#[test]
fn dats_library_metadata_and_databases() {
    let (_t, home, mut lib) = filled();
    let done = lib
        .reset(&[Part::Dats, Part::Library, Part::Metadata, Part::Databases])
        .unwrap();
    assert!(done.iter().all(|d| d.error.is_none()), "{done:?}");
    for t in [
        "dats",
        "roms",
        "files",
        "scan_roots",
        "matches",
        "game_meta",
        "meta_checked",
    ] {
        assert_eq!(count(&lib, &format!("SELECT count(*) FROM {t}")), 0, "{t}");
    }
    assert!(
        home.games().join("Game Boy/G.zip").is_file(),
        "the library list keeps files"
    );
    assert!(home.media().is_dir() && !home.media().join("GB").exists());
    assert!(!home.databases().join("openvgdb.sqlite").exists());
}

#[test]
fn every_setting_load_reads_is_reset() {
    // `load` names each key by its `settings::key` constant, and the
    // owner's are declared in one `owner_keys!` list, which is `OWNER`.
    let src = include_str!("../../settings/store.rs");
    let load = &src[..src.find("pub fn save").unwrap()];
    assert!(!load.contains("get(\""), "a key spelt out in load");
    let keys = include_str!("../../settings/key.rs");
    let owner = &keys[keys.find("owner_keys! {").unwrap()..];
    let owner = &owner[..owner.find("\n}").unwrap()];
    for piece in load.split("get(key::").skip(1) {
        let name = &piece[..piece.find(')').unwrap()];
        assert!(
            owner.contains(&format!("    {name} = ")),
            "{name} is a setting Reset doesn't reset"
        );
    }
    assert!(SETTING_KEYS.contains(&crate::settings::key::FS_THEME));
}

#[test]
fn without_a_romforge_folder_its_folders_are_unavailable() {
    let mut lib = Library::open_in_memory().unwrap();
    let info = lib.reset_preview().unwrap();
    assert!(!info.iter().find(|i| i.part == Part::Games).unwrap().available);
    let done = lib.reset(&[Part::Games, Part::Settings]).unwrap();
    assert!(done[0].error.is_none() && done[1].error.is_some(), "{done:?}");
}
