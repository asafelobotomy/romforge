//! Search's Auto-identify on the fixtures: a file is named only where
//! several facts agree, one from the file itself, and nothing contradicts;
//! never verified, and a name you forget isn't given again.

use romforge_core::view::RowStatus;
use romforge_core::{Library, Scope};

mod common;
use common::search::*;

/// A DAT with Dragon Quest III, a bad dump of it that many facts point
/// at, and a file only its size and words tie to a game: `(roms, dat)`.
fn dragon_quest(tmp: &std::path::Path) -> (std::path::PathBuf, std::path::PathBuf) {
    let dir = tmp.join("roms");
    std::fs::create_dir(&dir).unwrap();
    // The DAT's game: 64 KiB, serial SHVC-AQ3J-JPN.
    let original = snes_rom(b"DRAGONQUEST3         ", b"AQ3J", 0, 0x10000, 0x11);
    let h = romforge_core::hash::hash_stream(&original[..], original.len() as u64)
        .unwrap()
        .raw;
    let dat = tmp.join("snes.dat");
    std::fs::write(
        &dat,
        format!(
            r#"<datafile><header><name>Nintendo - Super Nintendo Entertainment System</name></header>
  <game name="Dragon Quest III - Soshite Densetsu e... (Japan)"><serial>SHVC-AQ3J-JPN</serial><rom name="dq3.sfc" size="{}" crc="{}" md5="{}" sha1="{}"/></game>
  <game name="Super Puzzle Quest (Japan)"><rom name="spq.sfc" size="{}" crc="00000002" sha1="0000000000000000000000000000000000000002"/></game>
</datafile>"#,
            h.size, h.crc32, h.md5, h.sha1, h.size
        ),
    )
    .unwrap();
    // A bad dump: its name, header title, serial, platform, region and size
    // all point at the game.
    std::fs::write(
        dir.join("Dragon Quest III (Japan).sfc"),
        snes_rom(b"DRAGONQUEST3         ", b"AQ3J", 0, 0x10000, 0x33),
    )
    .unwrap();
    // Same size, and its words are in a DAT title: no more than that.
    std::fs::write(dir.join("Puzzle Quest.sfc"), vec![9u8; 0x10000]).unwrap();
    (dir, dat)
}

#[test]
fn names_only_what_many_facts_agree_on() {
    let tmp = tempfile::tempdir().unwrap();
    let (dir, dat) = dragon_quest(tmp.path());
    let mut lib = Library::open_in_memory().unwrap();
    lib.import_dat(&dat, None).unwrap();
    lib.scan(&dir, Scope::All).unwrap();

    // The queue says which are sure, and why the others aren't.
    let q = lib.search_queue(None).unwrap();
    let dq = q.iter().find(|i| i.title.starts_with("Dragon")).unwrap();
    let facts = dq.sure.as_deref().unwrap_or_else(|| panic!("{dq:?}"));
    assert!(facts.contains("serial"), "{facts}");
    assert!(facts.contains("Header is a"), "{facts}");
    assert!(facts.split("; ").count() >= romforge_core::suggest::MIN_FACTS);
    let pq = q.iter().find(|i| i.title.starts_with("Puzzle")).unwrap();
    assert!(pq.sure.is_none() && pq.doubt.is_some(), "{pq:?}");

    let done = lib
        .search_auto_with(None, &Default::default(), |_, _| {})
        .unwrap();
    assert_eq!(done.len(), 2, "{done:?}");
    let named = done.iter().find(|a| a.file.starts_with("Dragon")).unwrap();
    assert_eq!(
        named.named.as_deref(),
        Some("Dragon Quest III - Soshite Densetsu e... (Japan)"),
        "{done:?}"
    );
    let left = done.iter().find(|a| a.file.starts_with("Puzzle")).unwrap();
    assert!(left.named.is_none() && left.why_not.is_some(), "{done:?}");

    // Identified by you, never verified; Details says romforge picked it.
    let rows = lib.library_view().unwrap().rows;
    let row = rows
        .iter()
        .find(|r| r.title.starts_with("Dragon Quest III - Soshite"))
        .unwrap_or_else(|| panic!("{rows:?}"));
    assert_eq!(row.status, RowStatus::ByYou);
    let d = lib.game_detail(&row.id).unwrap();
    assert!(
        d.auto.as_deref().is_some_and(|a| a.contains("serial")),
        "{:?}",
        d.auto
    );

    // Forgotten, it isn't named again.
    lib.forget_identity(&row.id).unwrap();
    let again = lib
        .search_auto_with(None, &Default::default(), |_, _| {})
        .unwrap();
    let dq = again.iter().find(|a| a.file.starts_with("Dragon")).unwrap();
    assert!(dq.named.is_none(), "{again:?}");
    assert!(dq.why_not.as_deref().unwrap().contains("forgot"), "{again:?}");
    // Named by hand, it is yours: no longer romforge's pick.
    let row = lib
        .library_view()
        .unwrap()
        .rows
        .into_iter()
        .find(|r| r.title.starts_with("Dragon"))
        .unwrap();
    lib.identify_as(
        &row.id,
        "snes",
        "Dragon Quest III - Soshite Densetsu e... (Japan)",
    )
    .unwrap();
    let rows = lib.library_view().unwrap().rows;
    let row = rows.iter().find(|r| r.status == RowStatus::ByYou).unwrap();
    assert_eq!(lib.game_detail(&row.id).unwrap().auto, None);
}

#[test]
fn scan_folder_and_refresh_auto_identify_when_set() {
    let tmp = tempfile::tempdir().unwrap();
    let (dir, dat) = dragon_quest(tmp.path());
    let mut lib = Library::open_in_memory().unwrap();
    lib.import_dat(&dat, None).unwrap();

    // Off (the default): the scan names nothing.
    let scan = lib.scan_folder(&dir).unwrap();
    assert_eq!(scan.report.auto_named, 0);
    let by_you = |lib: &Library| {
        lib.library_view()
            .unwrap()
            .rows
            .iter()
            .filter(|r| r.status == RowStatus::ByYou)
            .count()
    };
    assert_eq!(by_you(&lib), 0);

    // On: Refresh ends with Auto-identify, which names only the sure one.
    let mut s = lib.settings().unwrap();
    s.auto_identify = true;
    lib.save_settings(&s).unwrap();
    let results = lib.refresh_settings(&Default::default(), |_, _| {}).unwrap();
    let named: usize = results.iter().flatten().map(|r| r.auto_named).sum();
    assert_eq!(named, 1, "{results:?}");
    assert_eq!(by_you(&lib), 1);
}
