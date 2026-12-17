//! A BIOS pack in a RAR, or a RAR volume set, is read like a zip: its
//! members matched by contents and copied out of it.

use super::*;

#[test]
fn a_rar_and_a_volume_set_are_read_and_imported() {
    let t = tempfile::tempdir().unwrap();
    let home = Home::create(t.path()).unwrap();
    let dir = t.path().join("db");
    std::fs::create_dir_all(&dir).unwrap();
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/rar");
    // The fixtures' `Pattern.bin`.
    let pattern: Vec<u8> = (0..8192u32)
        .map(|i| (((i * 31) ^ (i >> 7)) % 251) as u8)
        .collect();
    let doc = serde_json::json!({"items": [
        {"id": "bluemsx", "profile": {"cores": ["bluemsx"], "systems": ["msx"],
            "files": [{"name": "MSX.rom", "required": true, "sha1": sha1(&pattern)}]}}
    ]});
    std::fs::write(dir.join(FILE), doc.to_string()).unwrap();
    let drop = t.path().join("drop");
    std::fs::create_dir_all(&drop).unwrap();
    for f in ["vol5.part1.rar", "vol5.part2.rar", "rar4.rar"] {
        std::fs::copy(fixtures.join(f), drop.join(f)).unwrap();
    }
    let paths = vec![drop.clone()];
    let env = Env::default();
    let p = plan(&dir, &home, &env, &paths, &mut |_, _, _| {}).unwrap();
    assert!(p.skipped.is_empty(), "{:?}", p.skipped);
    let mut accepted: Vec<_> = p
        .files
        .iter()
        .filter(|f| f.matched == Match::Accepted)
        .map(|f| f.source.shown())
        .collect();
    accepted.sort();
    let shown = |rar: &str| format!("{} › Pattern.bin", drop.join(rar).display());
    assert_eq!(
        accepted,
        [shown("rar4.rar"), shown("vol5.part1.rar")],
        "the set once, from its first volume"
    );
    let conn = crate::db::open_in_memory().unwrap();
    let done = apply(&conn, &dir, &home, &env, &paths, &[], false, &mut |_, _, _| {}).unwrap();
    assert_eq!(done.written, 1);
    assert_eq!(
        std::fs::read(home.bios().join("RetroArch/MSX.rom")).unwrap(),
        pattern
    );
}
