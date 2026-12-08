//! A set two arcade systems' DATs verify goes to the one Settings put
//! first (by default the systems table's order), not whichever came first.

use std::io::Write;

use romforge_core::home::Home;
use romforge_core::view::RowStatus;
use romforge_core::{Library, Scope};

fn mame_xml(build: &str, rom: &[u8]) -> String {
    let d = romforge_core::hash::hash_stream(rom, rom.len() as u64)
        .unwrap()
        .raw;
    format!(
        "<?xml version=\"1.0\"?>\n<mame build=\"{build}\">\n<machine name=\"puckman\"><description>Puck Man</description>\
         <rom name=\"pm1.6e\" size=\"{}\" crc=\"{}\" sha1=\"{}\"/></machine>\n</mame>\n",
        rom.len(),
        d.crc32,
        d.sha1
    )
}

fn planned_system(first: &str) -> Vec<String> {
    let tmp = tempfile::tempdir().unwrap();
    let home = Home::create(tmp.path()).unwrap();
    let dir = tmp.path().join("arcade");
    std::fs::create_dir_all(&dir).unwrap();
    let rom: Vec<u8> = (0..4096u32).map(|i| (i % 239) as u8).collect();
    let mut z = zip::ZipWriter::new(std::fs::File::create(dir.join("puckman.zip")).unwrap());
    z.start_file("pm1.6e", zip::write::SimpleFileOptions::default())
        .unwrap();
    z.write_all(&rom).unwrap();
    z.finish().unwrap();

    let mut lib = Library::open(home.db()).unwrap();
    for (system, build, source) in [
        (
            "MAME 2003-Plus",
            "0.78",
            "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/mame/MAME%202003-Plus%20XML.xml",
        ),
        ("Arcade", "0.289", "mame -listxml (0.289)"),
    ] {
        let xml = mame_xml(build, &rom);
        lib.import_dat_bytes(xml.as_bytes(), source, Some(system))
            .unwrap();
    }
    let mut s = lib.settings().unwrap();
    s.arcade_first = first.into();
    lib.save_settings(&s).unwrap();
    lib.scan(&dir, Scope::All).unwrap();
    let verified: Vec<String> = lib
        .library_view()
        .unwrap()
        .rows
        .into_iter()
        .filter(|r| r.title == "puckman" && r.status == RowStatus::Verified)
        .filter_map(|r| r.system)
        .collect();
    assert_eq!(verified.len(), 2, "verified in both: {verified:?}");
    let plan = lib.import_plan(Some(&dir)).unwrap();
    plan.items.into_iter().map(|i| i.system).collect()
}

#[test]
fn a_set_both_arcade_dats_verify_goes_where_settings_say() {
    assert_eq!(planned_system(""), ["Arcade"], "the table's order");
    assert_eq!(planned_system("MAME 2003-Plus"), ["MAME 2003-Plus"]);
}

#[test]
fn only_an_arcade_system_can_come_first() {
    let mut lib = Library::open_in_memory().unwrap();
    let mut s = lib.settings().unwrap();
    s.arcade_first = "SNES".into();
    assert!(lib.save_settings(&s).is_err());
}
