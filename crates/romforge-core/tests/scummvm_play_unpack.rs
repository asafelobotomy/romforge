//! Play on a ScummVM game still in its zip: "Unpack here" (a folder beside
//! the archive, journaled, undone) and "Unpack to cache" (a copy romforge
//! plays from while the archive stays). Always on copies in temp folders.

use std::io::Write as _;
use std::path::Path;

use romforge_core::home::Home;
use romforge_core::job::Cancel;
use romforge_core::view::{GameRow, RowStatus};
use romforge_core::{Library, Scope};

fn md5_hex(data: &[u8]) -> String {
    romforge_core::hash::hash_stream(data, data.len() as u64)
        .unwrap()
        .raw
        .md5
}

fn files_under(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = walkdir::WalkDir::new(dir)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
        .map(|e| e.path().strip_prefix(dir).unwrap().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

/// Beneath a Steel Sky's two listed files (one by its first bytes, one by
/// its last), a file the list doesn't name, and the list itself.
fn sky() -> (Vec<(&'static str, Vec<u8>)>, String) {
    let dnr: Vec<u8> = (0..80u8).collect();
    let dsk: Vec<u8> = (0..9000u32).map(|i| (i % 251) as u8).collect();
    let list = format!(
        "scummvm (\n\tversion \"2.9.0\"\n)\n\ngame (\n\tname \"sky\"\n\ttitle \"Beneath a Steel Sky\"\n\textra \"CD\"\n\tlanguage \"en\"\n\tplatform \"pc\"\n\trom ( name \"sky.dnr\" size 80 md5-5000 {} )\n\trom ( name \"sky.dsk\" size -1 md5-5000 t:{} )\n)\n",
        md5_hex(&dnr),
        md5_hex(&dsk[dsk.len() - 5000..])
    );
    let files = vec![
        ("Steel Sky/SKY.DNR", dnr),
        ("Steel Sky/SKY.DSK", dsk),
        ("Steel Sky/ART/ROOM1.IMG", vec![7u8; 300]),
    ];
    (files, list)
}

fn zip(path: &Path, files: &[(&str, Vec<u8>)]) {
    let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    for (name, data) in files {
        z.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(data).unwrap();
    }
    z.finish().unwrap();
}

/// A library (with a RomForge folder) holding Beneath a Steel Sky in a
/// zip under `incoming/`: (temp dir, its RomForge folder, the library,
/// the archive, its files).
/// A packed game's members: name and bytes.
type Members = Vec<(&'static str, Vec<u8>)>;

fn packed() -> (tempfile::TempDir, Home, Library, std::path::PathBuf, Members) {
    let tmp = tempfile::tempdir().unwrap();
    let home = Home::create(tmp.path()).unwrap();
    let incoming = tmp.path().join("incoming");
    std::fs::create_dir_all(&incoming).unwrap();
    let (files, list) = sky();
    let archive = incoming.join("Steel Sky (CD).zip");
    zip(&archive, &files);
    let mut lib = Library::open(home.db()).unwrap();
    lib.scummvm_import(list.as_bytes()).unwrap();
    lib.scan(&incoming, Scope::All).unwrap();
    (tmp, home, lib, archive, files)
}

fn the_game(lib: &Library) -> GameRow {
    let rows = lib.library_view().unwrap().rows;
    rows.into_iter()
        .find(|r| r.status == RowStatus::Detected)
        .unwrap()
}

#[test]
fn unpack_here_puts_the_folder_beside_the_archive() {
    let (_tmp, _home, mut lib, archive, files) = packed();
    let sky = the_game(&lib);
    assert!(sky.packed && !sky.can_play);
    assert!(!lib.scummvm_cached(&sky.id).unwrap());

    let r = lib.scummvm_unpack_here(&sky.id, &Cancel::default()).unwrap();
    assert!(r.failed.is_empty(), "{:?}", r.failed);
    // Named as the archive, not renamed, beside it.
    let target = archive.with_file_name("Steel Sky (CD)");
    let unpacked = files_under(&target);
    for n in ["SKY.DNR", "SKY.DSK", "ART/ROOM1.IMG", "sky.scummvm"] {
        assert!(unpacked.contains(&n.to_owned()), "{unpacked:?}");
    }
    assert_eq!(std::fs::read(target.join("SKY.DSK")).unwrap(), files[1].1);
    assert!(!archive.exists(), "the archive went to the trash");
    let sky = the_game(&lib);
    assert_eq!(sky.folder.as_deref(), Some(target.to_str().unwrap()));
    assert!(!sky.packed && sky.playable && sky.can_play);

    lib.cleanup_undo(None).unwrap();
    assert!(archive.exists() && !target.exists());
}

#[test]
fn unpack_to_cache_leaves_the_archive_and_plays_from_the_copy() {
    let (tmp, home, lib, archive, files) = packed();
    let sky = the_game(&lib);
    let cache = tmp.path().join("cache");
    let view = lib.library_view().unwrap();
    let conn = rusqlite::Connection::open(home.db()).unwrap();
    let dir = romforge_core::cleanup::unpack_cached(&conn, &view, &sky.id, &cache).unwrap();
    assert!(dir.starts_with(&cache));
    assert_eq!(std::fs::read(dir.join("SKY.DSK")).unwrap(), files[1].1);
    assert!(dir.join("sky.scummvm").is_file());
    assert!(archive.exists(), "the archive stays");
    assert_eq!(
        romforge_core::cleanup::cached_copy_in(&cache, &archive),
        Some(dir.clone())
    );
    // Asked again: the same copy, not unpacked twice.
    std::fs::write(dir.join("mine.txt"), b"x").unwrap();
    assert_eq!(
        romforge_core::cleanup::unpack_cached(&conn, &view, &sky.id, &cache).unwrap(),
        dir
    );
    assert!(dir.join("mine.txt").exists());
    // The archive changed: the copy is stale and isn't used.
    zip(&archive, &files[..2]);
    assert_eq!(romforge_core::cleanup::cached_copy_in(&cache, &archive), None);
}

#[test]
fn the_unpack_cache_is_swept_as_settings_say() {
    use romforge_core::cleanup::{CacheKeep, mark_played, sweep_cache_in};
    let (tmp, home, lib, archive, files) = packed();
    let sky = the_game(&lib);
    let cache = tmp.path().join("cache");
    let view = lib.library_view().unwrap();
    let conn = rusqlite::Connection::open(home.db()).unwrap();
    let dir = romforge_core::cleanup::unpack_cached(&conn, &view, &sky.id, &cache).unwrap();
    let part = cache.join("cut-short.part");
    std::fs::create_dir_all(&part).unwrap();
    let mark = dir.join(".romforge-unpacked");
    let days_ago = |n: u64| {
        let t = std::time::SystemTime::now() - std::time::Duration::from_secs(n * 86_400);
        let f = std::fs::File::options().write(true).open(&mark).unwrap();
        f.set_modified(t).unwrap();
    };

    // Still its archive's copy, played 10 days ago: auto and "keep" keep
    // it, "after 30 days" too; a new .part folder stays.
    days_ago(10);
    assert_eq!(sweep_cache_in(&cache, CacheKeep::All).unwrap().0, 0);
    assert_eq!(sweep_cache_in(&cache, CacheKeep::Needed).unwrap().0, 0);
    assert_eq!(sweep_cache_in(&cache, CacheKeep::Days(30)).unwrap().0, 0);
    assert!(dir.is_dir() && part.is_dir());
    // After 7 days: unplayed for 10, it goes; playing it again keeps it.
    mark_played(&dir);
    assert_eq!(sweep_cache_in(&cache, CacheKeep::Days(7)).unwrap().0, 0);
    days_ago(10);
    let (gone, freed) = sweep_cache_in(&cache, CacheKeep::Days(7)).unwrap();
    assert_eq!(gone, 1);
    assert!(freed >= files.iter().map(|f| f.1.len() as u64).sum::<u64>());
    assert!(!dir.exists());

    // Auto: the archive changed, so its copy goes; "keep" never removes it.
    let dir = romforge_core::cleanup::unpack_cached(&conn, &view, &sky.id, &cache).unwrap();
    zip(&archive, &files[..2]);
    assert_eq!(sweep_cache_in(&cache, CacheKeep::All).unwrap().0, 0);
    assert!(dir.is_dir());
    assert_eq!(sweep_cache_in(&cache, CacheKeep::Needed).unwrap().0, 1);
    assert!(!dir.exists() && part.is_dir());
}

#[test]
fn the_unpack_cache_setting_is_checked() {
    let s = |how: &str, days| romforge_core::settings::Settings {
        unpack_cache: how.into(),
        unpack_cache_days: days,
        ..Default::default()
    };
    assert_eq!(s("", 30).validated().unwrap().unpack_cache, "auto");
    assert!(s("days", 0).validated().is_err());
    assert!(s("weekly", 30).validated().is_err());
    use romforge_core::cleanup::CacheKeep;
    assert_eq!(
        s("days", 14).validated().unwrap().unpack_cache_keep(),
        CacheKeep::Days(14)
    );
    assert_eq!(s("keep", 0).unpack_cache_keep(), CacheKeep::All);
    assert_eq!(s("auto", 0).unpack_cache_keep(), CacheKeep::Needed);
}
