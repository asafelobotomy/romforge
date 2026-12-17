//! Redump's extras (cue sheets, SBI, disc keys) written beside verified
//! games from the kept packs, and taken away again by Undo.

use std::io::Write as _;
use std::path::Path;

use romforge_core::discfix::{Extra, pack_path};
use romforge_core::hash::hash_stream;
use romforge_core::{Library, Scope};

fn pack(cache: &Path, extra: Extra, code: &str, entries: &[(&str, &[u8])]) {
    let path = pack_path(cache, extra, code);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    for (name, data) in entries {
        z.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(data).unwrap();
    }
    z.finish().unwrap();
}

fn rom(name: &str, d: &[u8]) -> String {
    let x = hash_stream(d, d.len() as u64).unwrap().raw;
    format!(
        r#"<rom name="{name}" size="{}" crc="{}" md5="{}" sha1="{}"/>"#,
        x.size, x.crc32, x.md5, x.sha1
    )
}

#[test]
fn a_renamed_ps1_game_gets_its_cue_and_sbi() {
    let dir = tempfile::tempdir().unwrap();
    let cache = dir.path().join("cache");
    // SAFETY: the only test in this binary; set before any thread reads it.
    unsafe { std::env::set_var("ROMFORGE_CACHE", &cache) };
    let games = dir.path().join("games");
    std::fs::create_dir_all(&games).unwrap();
    let (t1, t2) = (vec![1u8; 4 * 2352], vec![2u8; 3 * 2352]);
    // The tracks under names of their own, and no cue sheet.
    std::fs::write(games.join("medi 1.bin"), &t1).unwrap();
    std::fs::write(games.join("medi 2.bin"), &t2).unwrap();
    let cue = "FILE \"MediEvil (Europe) (Track 1).bin\" BINARY\r\n  TRACK 01 MODE2/2352\r\n    INDEX 01 00:00:00\r\nFILE \"MediEvil (Europe) (Track 2).bin\" BINARY\r\n  TRACK 02 AUDIO\r\n    INDEX 00 00:00:00\r\n    INDEX 01 00:02:00\r\n";
    let dat = dir.path().join("psx.dat");
    std::fs::write(
        &dat,
        format!(
            r#"<datafile><header><name>Sony - PlayStation</name><homepage>redump.org</homepage><url>http://redump.org/</url></header><game name="MediEvil (Europe)">{}{}{}</game></datafile>"#,
            rom("MediEvil (Europe) (Track 1).bin", &t1),
            rom("MediEvil (Europe) (Track 2).bin", &t2),
            rom("MediEvil (Europe).cue", cue.as_bytes()),
        ),
    )
    .unwrap();
    pack(
        &cache,
        Extra::Cue,
        "psx",
        &[("MediEvil (Europe).cue", cue.as_bytes())],
    );
    pack(
        &cache,
        Extra::Sbi,
        "psx",
        &[("MediEvil (Europe).sbi", b"SBI\0\x03\x08\x05\x01")],
    );

    let mut lib = Library::open_in_memory().unwrap();
    lib.import_dat(&dat, None).unwrap();
    lib.scan(&games, Scope::All).unwrap();

    let found = lib.disc_extras(false).unwrap();
    assert!(found.errors.is_empty(), "{:?}", found.errors);
    let mut kinds: Vec<Extra> = found.fixes.iter().map(|f| f.extra).collect();
    kinds.sort_by_key(|k| k.ext());
    assert_eq!(kinds, [Extra::Cue, Extra::Sbi], "{:?}", found.fixes);
    let games = games.canonicalize().unwrap();
    let written_cue = games.join("MediEvil (Europe).cue");
    let written_sbi = games.join("MediEvil (Europe).sbi");

    let done = lib.apply_disc_extras(None).unwrap();
    assert_eq!(done.written.len(), 2, "{done:?}");
    let text = std::fs::read_to_string(&written_cue).unwrap();
    assert!(text.starts_with("FILE \"medi 1.bin\" BINARY"), "{text}");
    assert!(text.contains("FILE \"medi 2.bin\" BINARY"), "{text}");
    assert_eq!(std::fs::read(&written_sbi).unwrap(), b"SBI\0\x03\x08\x05\x01");

    // Nothing more to do, and nothing is written over.
    assert!(lib.disc_extras(false).unwrap().fixes.is_empty());

    lib.cleanup_undo(None).unwrap();
    assert!(!written_cue.exists() && !written_sbi.exists());
    assert!(games.join("medi 1.bin").exists());

    // Convert, with no cue beside the tracks: Redump's gives the pregaps.
    lib.save_settings(&romforge_core::settings::Settings {
        staging_dir: Some(dir.path().join("staging")),
        ..romforge_core::settings::Settings::default()
    })
    .unwrap();
    let plan = lib.convert_plan(None).unwrap();
    assert_eq!(plan.items.len(), 1, "{plan:?}");
    let report = lib.cleanup_apply(&plan, |_, _| {}).unwrap();
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    let chd = plan.items[0].target.clone();
    let members = romforge_core::disc::chd_members(&chd).unwrap();
    assert_eq!(members.len(), 2);
}
