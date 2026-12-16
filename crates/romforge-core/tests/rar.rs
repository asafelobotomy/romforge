//! RAR archives (read only): scanned and identified like zips and 7z,
//! patches found in them, and repacked into a zip by Cleanup & rename.
//! The fixtures in `fixtures/rar/` were made once with RARLAB's `rar`.

use std::collections::BTreeMap;

use romforge_core::cleanup::Format;
use romforge_core::layout::TRASH_DIR;
use romforge_core::{Library, LibraryFilter, Scope, Status};

mod common;
use common::cleanup::*;
use common::fixtures;

fn scanned() -> (Library, BTreeMap<String, Status>, romforge_core::ScanReport) {
    let mut lib = Library::open_in_memory().unwrap();
    for d in ["gb.dat", "nes.dat"] {
        lib.import_dat(fixtures().join("dats").join(d), None).unwrap();
    }
    let root = fixtures().join("rar");
    let report = lib.scan(&root, Scope::All).unwrap();
    let prefix = format!("{}/", std::fs::canonicalize(&root).unwrap().display());
    let files = lib
        .files(&LibraryFilter::default())
        .unwrap()
        .into_iter()
        .map(|f| {
            (
                f.display_path().strip_prefix(&prefix).unwrap().to_owned(),
                f.status,
            )
        })
        .collect();
    (lib, files, report)
}

#[test]
fn rar_members_are_identified_like_zip_members() {
    let (_, files, report) = scanned();
    // The same ROM in three archives: one match, the others its duplicates.
    for p in [
        "rar5.rar#Test GB.gb",
        "rar4.rar#Test GB.gb",
        "Test GB.rar#Test GB.gb",
    ] {
        assert!(
            matches!(files.get(p), Some(Status::Matched | Status::Duplicate)),
            "{p}: {files:?}"
        );
    }
    // A headered NES ROM in a solid RAR, after a member it doesn't want.
    assert_eq!(
        files.get("solid5.rar#Test NES (iNES).nes"),
        Some(&Status::Matched),
        "{files:?}"
    );
    // A volume set is read once, from its first volume.
    assert!(
        files
            .keys()
            .all(|p| !p.starts_with("vol5.part2") && !p.starts_with("vol4.r00"))
    );
    // An encrypted RAR is an error saying why, not a silent skip.
    assert!(
        report
            .errors
            .iter()
            .any(|(p, _, e)| p.ends_with("encrypted.rar") && e.contains("password")),
        "{:?}",
        report.errors
    );
}

#[test]
fn a_patch_in_a_rar_is_read() {
    let rar = fixtures().join("rar/patches.rar");
    let p = romforge_core::patcher::read_patch(&fixtures().join("rar/patches.rar#djw.xdelta")).unwrap();
    assert_eq!(p.name, "djw.xdelta");
    assert_eq!(
        p.data,
        std::fs::read(fixtures().join("patches/djw.xdelta")).unwrap()
    );
    let many = romforge_core::patcher::read_patch(&rar).unwrap_err().to_string();
    assert!(many.contains("2 patches"), "{many}");
}

/// RAR can't be written: Cleanup & rename repacks the game into a zip,
/// checks it, and keeps the RAR in the trash for undo.
#[test]
fn cleanup_repacks_a_rar_into_a_zip_and_undo_restores_it() {
    let mut s = setup(false, &[("../rar/Test GB.rar", "Test GB.rar")], &["gb.dat"]);
    let plan = s.lib.cleanup_plan(None).unwrap();
    let gb = plan.items.iter().find(|i| i.title == "Test GB").expect("planned");
    assert_eq!(gb.format, Format::Zip);
    assert_eq!(gb.target, s.library.join("Game Boy/Test GB.zip"));
    assert_eq!(gb.trash, [s.source.join("Test GB.rar")]);
    let original = std::fs::read(s.source.join("Test GB.rar")).unwrap();

    let report = s.lib.cleanup_apply(&plan, |_, _| {}).unwrap();
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    let zip = s.library.join("Game Boy/Test GB.zip");
    assert!(zip_names(&zip).contains(&"Test GB.gb".to_owned()));
    let trashed = s
        .source
        .join(TRASH_DIR)
        .join(report.batch_id.to_string())
        .join("Test GB.rar");
    assert_eq!(std::fs::read(&trashed).unwrap(), original);

    let undone = s.lib.cleanup_undo(None).unwrap();
    assert!(undone.failed.is_empty(), "{:?}", undone.failed);
    assert_eq!(std::fs::read(s.source.join("Test GB.rar")).unwrap(), original);
    assert!(!zip.exists());
}

/// A volume set is stamped by all its volumes: a change to a later one
/// alone reads the set again on the next scan.
#[test]
fn a_changed_later_volume_reads_its_set_again() {
    let t = tempfile::tempdir().unwrap();
    for v in ["vol5.part1.rar", "vol5.part2.rar"] {
        std::fs::copy(fixtures().join("rar").join(v), t.path().join(v)).unwrap();
    }
    let mut lib = Library::open_in_memory().unwrap();
    let opts = romforge_core::ScanOptions {
        all_files: true,
        ..Default::default()
    };
    let scan = |lib: &mut Library| lib.scan_with(t.path(), Scope::All, &opts, |_| {}).unwrap();
    assert_eq!(scan(&mut lib).hashed, 1);
    assert_eq!(scan(&mut lib).unchanged, 1, "nothing changed");
    let later = std::fs::File::options()
        .write(true)
        .open(t.path().join("vol5.part2.rar"))
        .unwrap();
    let when = later.metadata().unwrap().modified().unwrap() + std::time::Duration::from_secs(60);
    later.set_modified(when).unwrap();
    let again = scan(&mut lib);
    assert_eq!((again.unchanged, again.hashed), (0, 1), "{again:?}");
}
