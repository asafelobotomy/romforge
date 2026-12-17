//! A file only whose name a place lists, with no hash there, and whose
//! contents another emulator knows under another name (melonDS's
//! `bios7.bin`, DeSmuME's `biosnds7.rom`): accepted, unless some emulator
//! loads the two names as two files.

use super::*;

#[test]
fn a_dump_known_under_another_name_is_accepted_under_this_one() {
    let t = tempfile::tempdir().unwrap();
    let home = Home::create(t.path()).unwrap();
    let dir = t.path().join("db");
    std::fs::create_dir_all(&dir).unwrap();
    let arm7 = b"arm7 bios".to_vec();
    let gba = b"gba  bios".to_vec();
    let n = arm7.len();
    let doc = serde_json::json!({"items": [
        {"id": "melonds", "profile": {"display_name": "melonDS", "cores": ["melonds"],
            "systems": ["nintendo-ds"],
            "files": [{"name": "bios7.bin", "required": true, "size": n}]}},
        // Profiles romforge runs no core of still say what files are.
        {"id": "other", "profile": {"systems": ["nintendo-ds"],
            "files": [{"name": "biosnds7.rom", "size": n, "sha1": sha1(&arm7)}]}},
        {"id": "both", "profile": {"systems": ["nintendo-ds"], "files": [
            {"name": "bios7.bin", "size": n},
            {"name": "gba_bios.bin", "size": n, "sha1": sha1(&gba)}]}}
    ]});
    std::fs::write(dir.join(FILE), doc.to_string()).unwrap();
    let drop = t.path().join("drop");
    for (rel, data) in [("a/bios7.bin", &arm7), ("b/bios7.bin", &gba), ("arm7.bin", &arm7)] {
        std::fs::create_dir_all(drop.join(rel).parent().unwrap()).unwrap();
        std::fs::write(drop.join(rel), data).unwrap();
    }
    let paths = vec![drop.clone()];
    let env = Env::default();
    let p = plan(&dir, &home, &env, &paths, &mut |_, _, _| {}).unwrap();
    let by = |rel: &str| {
        let shown = drop.join(rel).display().to_string();
        p.files.iter().find(|f| f.shown == shown).unwrap()
    };
    let a = by("a/bios7.bin");
    assert_eq!(a.matched, Match::Accepted);
    let places: Vec<_> = a.targets.iter().map(|t| t.place.clone()).collect();
    assert_eq!(
        places,
        [
            home.bios().join("RetroArch/bios7.bin"),
            home.bios().join("melonds/bios7.bin")
        ],
        "the core's and the standalone emulator's"
    );
    assert_eq!(
        by("b/bios7.bin").matched,
        Match::NameOnly,
        "a GBA BIOS: one emulator loads bios7.bin and gba_bios.bin as two files"
    );
    assert_eq!(
        by("arm7.bin").matched,
        Match::Unknown,
        "only under the place's name"
    );

    let conn = crate::db::open_in_memory().unwrap();
    apply(&conn, &dir, &home, &env, &paths, &[], false, &mut |_, _, _| {}).unwrap();
    let r = report(&conn, &dir, &home, &env).unwrap();
    let ds = r.systems.iter().find(|s| s.key == "Nintendo DS").unwrap();
    let melon = ds
        .emulators
        .iter()
        .find(|e| e.name == "retroarch:melonds")
        .unwrap();
    let f = melon.files.iter().find(|f| f.name == "bios7.bin").unwrap();
    assert_eq!(f.state, State::Accepted, "checked as accepted, not only present");
}

#[test]
fn a_regional_file_borrows_only_its_regions_dumps() {
    let doc = serde_json::json!({"items": [
        {"id": "gpgx", "profile": {"systems": ["sega-cd"], "files": [
            {"name": "bios_CD_U.bin", "size": 4, "region": ["north-america"]}]}},
        {"id": "pico", "profile": {"systems": ["sega-cd"], "files": [
            {"name": "us_scd1_9210.bin", "size": 4, "region": ["north-america"],
             "sha1": "1111111111111111111111111111111111111111"},
            {"name": "jp_mcd1_9112.bin", "size": 4, "region": ["japan"],
             "sha1": "2222222222222222222222222222222222222222"},
            {"name": "other.bin", "size": 8, "sha1": "3333333333333333333333333333333333333333"}]}}
    ]})
    .to_string();
    let (profiles, _) = super::super::data::parse(doc.as_bytes()).unwrap();
    let f = &profiles[0].files[0];
    assert_eq!(f.alike_sha1, ["1111111111111111111111111111111111111111"]);
    assert!(f.known_sha1.is_empty(), "known hashes are by name only");
}
