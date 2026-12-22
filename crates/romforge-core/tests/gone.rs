//! Files deleted, moved or renamed outside romforge: their paths leave the
//! library and a game's details. Always on copies in temp folders.

use std::path::{Path, PathBuf};

use romforge_core::view::GameRow;
use romforge_core::{Library, ScanOptions, Scope};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

fn folder(dir: &Path, name: &str, files: &[&str]) -> PathBuf {
    let d = dir.join(name);
    std::fs::create_dir_all(&d).unwrap();
    for f in files {
        let from = fixtures().join("roms").join(f);
        std::fs::copy(&from, d.join(from.file_name().unwrap())).unwrap();
    }
    d.canonicalize().unwrap()
}

fn library(db: &Path) -> Library {
    let mut lib = Library::open(db).unwrap();
    lib.import_dat(fixtures().join("dats/gb.dat"), None).unwrap();
    lib.import_dat(fixtures().join("dats/nes.dat"), None).unwrap();
    lib
}

fn row(lib: &Library, title: &str) -> Option<GameRow> {
    let rows = lib.library_view().unwrap().rows;
    rows.into_iter().find(|r| r.title == title)
}

fn paths(lib: &Library, title: &str) -> Vec<String> {
    let id = row(lib, title).unwrap().id;
    let files = lib.game_detail(&id).unwrap().files;
    files.into_iter().map(|f| f.path).collect()
}

const GB: &str = "gb/Test GB.gb";
const NES: &str = "nes/Test NES (iNES).nes";

#[test]
fn a_moved_file_shows_only_where_it_is_now() {
    let tmp = tempfile::tempdir().unwrap();
    let old = folder(tmp.path(), "old", &[GB, NES]);
    let new = folder(tmp.path(), "new", &[]);
    let mut lib = library(&tmp.path().join("library.db"));
    lib.scan(&old, Scope::All).unwrap();
    std::fs::rename(old.join("Test GB.gb"), new.join("Renamed.gb")).unwrap();

    // Before anything is scanned again its details don't name the old path.
    let id = row(&lib, "Test GB").unwrap().id;
    let d = lib.game_detail(&id).unwrap();
    assert_eq!((d.files.len(), d.gone, d.row.files, d.away), (0, 1, 0, false));

    // Scanning only the new folder forgets the old path, and the file is
    // the game, not a duplicate of the one that is gone.
    let r = lib.scan_folder(&new).unwrap().report;
    assert_eq!(r.gone, 1);
    assert_eq!(
        paths(&lib, "Test GB"),
        [new.join("Renamed.gb").to_string_lossy().into_owned()]
    );
    let r = row(&lib, "Test GB").unwrap();
    assert_eq!((r.status.as_str(), r.files), ("verified", 1));
    assert!(row(&lib, "Test NES (iNES)").is_some(), "still there");
    assert_eq!(lib.forget_gone().unwrap(), 0);
}

#[test]
fn a_refresh_forgets_a_folder_scanned_once_and_deleted() {
    let tmp = tempfile::tempdir().unwrap();
    let source = folder(tmp.path(), "source", &[GB]);
    let once = folder(tmp.path(), "once", &[NES]);
    let mut lib = library(&tmp.path().join("library.db"));
    lib.scan_folder(&source).unwrap();
    lib.scan_folder(&once).unwrap();
    std::fs::remove_dir_all(&once).unwrap();

    let results = lib.refresh_settings(&ScanOptions::default(), |_, _| {}).unwrap();
    assert_eq!(results[0].as_ref().unwrap().gone, 1);
    assert!(row(&lib, "Test NES (iNES)").is_none());
    assert!(row(&lib, "Test GB").is_some());
    // The deleted folder isn't asked for again either.
    let all = lib.refresh(&ScanOptions::default(), |_, _| {}).unwrap();
    assert!(all.iter().all(Result::is_ok), "{all:?}");
}

#[test]
fn files_on_a_drive_that_is_not_connected_stay() {
    let tmp = tempfile::tempdir().unwrap();
    let source = folder(tmp.path(), "source", &[GB]);
    let db = tmp.path().join("library.db");
    let mut lib = library(&db);
    lib.scan(&source, Scope::All).unwrap();
    // As if it had been scanned from a card that is out now.
    let conn = rusqlite::Connection::open(&db).unwrap();
    let card = "/run/media/nobody/no-such-card";
    for table in ["files", "scan_roots"] {
        conn.execute(
            &format!("UPDATE {table} SET path = replace(path, ?1, ?2)"),
            [source.to_str().unwrap(), card],
        )
        .unwrap();
    }
    assert_eq!(lib.forget_gone().unwrap(), 0);
    let id = row(&lib, "Test GB").unwrap().id;
    let d = lib.game_detail(&id).unwrap();
    assert_eq!((d.files.len(), d.gone, d.away), (1, 0, true));
}

#[test]
fn a_deleted_picture_is_not_shown_and_is_looked_for_again() {
    let tmp = tempfile::tempdir().unwrap();
    let source = folder(tmp.path(), "source", &[GB]);
    let db = tmp.path().join("library.db");
    let mut lib = library(&db);
    lib.scan(&source, Scope::All).unwrap();
    let art = tmp.path().join("box.png");
    std::fs::write(&art, "png").unwrap();
    let conn = rusqlite::Connection::open(&db).unwrap();
    conn.execute(
        "INSERT INTO art (system_id, title, kind, path, checked_at)
         SELECT system_id, 'Test GB', 'boxart', ?1, '2026-12-01' FROM systems WHERE key = 'Game Boy'",
        [art.to_str().unwrap()],
    )
    .unwrap();
    let id = row(&lib, "Test GB").unwrap().id;
    assert!(lib.game_detail(&id).unwrap().art.contains_key("boxart"));
    std::fs::remove_file(&art).unwrap();
    assert!(lib.game_detail(&id).unwrap().art.is_empty());
    lib.forget_gone().unwrap();
    assert!(row(&lib, "Test GB").unwrap().pictures.is_empty());
    let checked: String = conn
        .query_row("SELECT checked_at FROM art WHERE path IS NULL", [], |r| r.get(0))
        .unwrap();
    assert_eq!(checked, "", "Enrich asks for it again");
}
