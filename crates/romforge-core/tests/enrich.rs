//! Milestone 3 against a local stand-in for libretro's servers.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use romforge_core::enrich::{ArtKind, EnrichOptions};
use romforge_core::{Library, Scope};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

/// Serves `files` (path -> body) over HTTP on 127.0.0.1, 404 for the rest.
/// Returns the base URL and the list of requested paths.
fn serve(files: HashMap<String, Vec<u8>>) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let log = Arc::new(Mutex::new(Vec::new()));
    let seen = log.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            if reader.read_line(&mut line).is_err() {
                continue;
            }
            loop {
                let mut h = String::new();
                if reader.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                    break;
                }
            }
            let path = line.split_whitespace().nth(1).unwrap_or("/").to_owned();
            seen.lock().unwrap().push(path.clone());
            let (status, body) = match files.get(&path) {
                Some(b) => ("200 OK", b.clone()),
                None => ("404 Not Found", b"not found".to_vec()),
            };
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(&body);
        }
    });
    (base, log)
}

#[test]
fn metadata_and_art_for_games_you_have() {
    let mut lib = Library::open_in_memory().unwrap();
    lib.import_dat(fixtures().join("dats/gb.dat"), None).unwrap();
    lib.scan(fixtures().join("roms/gb"), Scope::All).unwrap();

    let system = "Nintendo%20-%20Game%20Boy";
    let mut files = HashMap::new();
    files.insert(
        format!("/meta/genre/{system}.dat"),
        b"clrmamepro ( name \"x\" )\ngame (\n\tcomment \"Test GB\"\n\tgenre \"Puzzle\"\n\trom ( crc 00000000 )\n)\n".to_vec(),
    );
    files.insert(
        format!("/meta/developer/{system}.dat"),
        b"game ( name \"Test GB\" developer \"Nobody\" )\n".to_vec(),
    );
    files.insert(
        format!("/thumbs/{system}/Named_Boxarts/Test%20GB.png"),
        b"\x89PNG\r\n\x1a\nfake".to_vec(),
    );
    let (base, log) = serve(files);
    let cache = tempfile::tempdir().unwrap();
    let mut opts = EnrichOptions::new(cache.path());
    opts.metadata_base = format!("{base}/meta");
    opts.thumbnails_base = format!("{base}/thumbs");
    opts.art = vec![ArtKind::Boxart, ArtKind::Snap];
    opts.wikidata = None;
    opts.hasheous = None;

    let report = lib.enrich(&opts, |_| {}).unwrap();
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert_eq!(report.systems, 1);
    assert!(report.games >= 3, "{report:?}");
    assert_eq!(
        report.games_with_metadata,
        1,
        "{report:?} {:?}",
        log.lock().unwrap()
    );
    assert_eq!(report.art_saved, 1);
    assert_eq!(report.art_missing, report.games * 2 - 1);

    let info = lib.game_info("Test GB").unwrap();
    let g = &info[0];
    assert_eq!(g.title, "Test GB");
    assert_eq!(g.fields.get("genre").map(String::as_str), Some("Puzzle"));
    assert_eq!(g.fields.get("developer").map(String::as_str), Some("Nobody"));
    let png = &g.art[&ArtKind::Boxart];
    assert!(png.starts_with(cache.path()));
    assert_eq!(std::fs::read(png).unwrap(), b"\x89PNG\r\n\x1a\nfake");

    // A second run asks for nothing: metadata was checked, art is cached or
    // known missing.
    let before = log.lock().unwrap().len();
    let again = lib.enrich(&opts, |_| {}).unwrap();
    assert_eq!(log.lock().unwrap().len(), before, "no requests the second time");
    assert_eq!(again.art_cached, 1, "the one image on disk");
    assert_eq!(again.art_missing, report.games * 2 - 1, "the rest known missing");
    // --refresh fetches again.
    opts.refresh = true;
    lib.enrich(&opts, |_| {}).unwrap();
    assert!(log.lock().unwrap().len() > before);
}

/// libretro found the game by CRC under another name (No-Intro renamed it
/// since): its thumbnails go by libretro's name.
#[test]
fn thumbnails_by_libretros_own_name() {
    let mut lib = Library::open_in_memory().unwrap();
    lib.import_dat(fixtures().join("dats/gb.dat"), None).unwrap();
    lib.scan(fixtures().join("roms/gb"), Scope::All).unwrap();

    let system = "Nintendo%20-%20Game%20Boy";
    let mut files = HashMap::new();
    files.insert(
        format!("/meta/genre/{system}.dat"),
        b"game (\n\tcomment \"MD5 Only (World)\"\n\tgenre \"Racing\"\n\trom ( crc 849D60AE )\n)\n".to_vec(),
    );
    files.insert(
        format!("/thumbs/{system}/Named_Boxarts/MD5%20Only%20(World).png"),
        b"\x89PNG\r\n\x1a\nfake".to_vec(),
    );
    let (base, _log) = serve(files);
    let cache = tempfile::tempdir().unwrap();
    let mut opts = EnrichOptions::new(cache.path());
    opts.metadata_base = format!("{base}/meta");
    opts.thumbnails_base = format!("{base}/thumbs");
    opts.art = vec![ArtKind::Boxart];
    opts.wikidata = None;
    opts.hasheous = None;
    let report = lib.enrich(&opts, |_| {}).unwrap();
    assert!(report.errors.is_empty(), "{:?}", report.errors);

    let g = &lib.game_info("MD5 Only").unwrap()[0];
    assert_eq!(g.fields.get("genre").map(String::as_str), Some("Racing"));
    assert!(g.art.contains_key(&ArtKind::Boxart), "{g:?}");
}

/// A translation shows its base game's metadata and art where it has
/// none of its own; Enrich fetches the base too.
#[test]
fn derivatives_show_their_base() {
    use romforge_core::view::{Derived, Relation};
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("roms");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("Test GB (T-Eng).gb"), vec![9u8; 2048]).unwrap();
    let mut lib = Library::open_in_memory().unwrap();
    lib.import_dat(fixtures().join("dats/gb.dat"), None).unwrap();
    lib.scan(&dir, Scope::All).unwrap();
    let row = lib.search_queue(None).unwrap()[0].row_id.clone();
    let d = Derived {
        relation: Relation::Translation,
        base: "Test GB".into(),
        tag: Some("Eng".into()),
    };
    lib.identify_derived(&row, "Game Boy", &d).unwrap();

    let system = "Nintendo%20-%20Game%20Boy";
    let mut files = HashMap::new();
    files.insert(
        format!("/meta/genre/{system}.dat"),
        b"game (\n\tcomment \"Test GB\"\n\tgenre \"Puzzle\"\n)\n".to_vec(),
    );
    files.insert(
        format!("/thumbs/{system}/Named_Boxarts/Test%20GB.png"),
        b"\x89PNG\r\n\x1a\nfake".to_vec(),
    );
    let (base, _log) = serve(files);
    let cache = tempfile::tempdir().unwrap();
    let mut opts = EnrichOptions::new(cache.path());
    opts.metadata_base = format!("{base}/meta");
    opts.thumbnails_base = format!("{base}/thumbs");
    opts.art = vec![ArtKind::Boxart];
    opts.wikidata = None;
    opts.hasheous = None;
    let report = lib.enrich(&opts, |_| {}).unwrap();
    assert!(report.errors.is_empty(), "{:?}", report.errors);

    let v = lib.library_view().unwrap();
    let row = v.rows.iter().find(|r| r.title == d.title()).unwrap();
    let detail = lib.game_detail(&row.id).unwrap();
    assert_eq!(detail.fields.get("genre").map(String::as_str), Some("Puzzle"));
    assert!(detail.art.contains_key("boxart"), "{:?}", detail.art);
}

/// A Redump-only system (no No-Intro DAT) still gets libretro's art under
/// libretro's own name for it, and its other sources run.
#[test]
fn redump_only_systems_get_art() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("roms");
    std::fs::create_dir(&dir).unwrap();
    let disc = vec![3u8; 4096];
    std::fs::write(dir.join("melee.iso"), &disc).unwrap();
    let h = romforge_core::hash::hash_stream(&disc[..], disc.len() as u64)
        .unwrap()
        .raw;
    let dat = tmp.path().join("gc.dat");
    std::fs::write(
        &dat,
        format!(
            r#"<datafile><header><name>Nintendo - GameCube</name></header><game name="Melee (USA)"><rom name="Melee (USA).iso" size="{}" crc="{}" md5="{}" sha1="{}"/></game></datafile>"#,
            h.size, h.crc32, h.md5, h.sha1
        ),
    )
    .unwrap();
    let mut lib = Library::open_in_memory().unwrap();
    lib.import_dat(&dat, Some("GameCube")).unwrap();
    lib.scan(&dir, Scope::All).unwrap();

    let mut files = HashMap::new();
    files.insert(
        "/thumbs/Nintendo%20-%20GameCube/Named_Boxarts/Melee%20(USA).png".to_owned(),
        b"\x89PNG\r\n\x1a\nfake".to_vec(),
    );
    let (base, _log) = serve(files);
    let cache = tempfile::tempdir().unwrap();
    let mut opts = EnrichOptions::new(cache.path());
    opts.metadata_base = format!("{base}/meta");
    opts.thumbnails_base = format!("{base}/thumbs");
    opts.art = vec![ArtKind::Boxart];
    opts.wikidata = None;
    opts.hasheous = None;
    let report = lib.enrich(&opts, |_| {}).unwrap();
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert_eq!(report.art_saved, 1, "{report:?}");
}

/// An image host that says "slow down" is asked once, not once per game,
/// and its pictures aren't recorded as missing (so a later run asks again).
#[test]
fn a_rate_limiting_image_host_is_asked_once() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let asked = Arc::new(Mutex::new(0usize));
    let count = asked.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            loop {
                let mut h = String::new();
                if reader.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                    break;
                }
            }
            let (status, extra) = if line.contains("/thumbs/") {
                *count.lock().unwrap() += 1;
                ("429 Too Many Requests", "Retry-After: 1000\r\n")
            } else {
                ("404 Not Found", "")
            };
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\n{extra}Content-Length: 0\r\nConnection: close\r\n\r\n"
            );
        }
    });
    let mut lib = Library::open_in_memory().unwrap();
    lib.import_dat(fixtures().join("dats/gb.dat"), None).unwrap();
    lib.scan(fixtures().join("roms/gb"), Scope::All).unwrap();
    let cache = tempfile::tempdir().unwrap();
    let mut opts = EnrichOptions::new(cache.path());
    opts.metadata_base = format!("{base}/meta");
    opts.thumbnails_base = format!("{base}/thumbs");
    opts.art = vec![ArtKind::Boxart, ArtKind::Snap];
    opts.wikidata = None;
    opts.hasheous = None;
    let report = lib.enrich(&opts, |_| {}).unwrap();
    assert!(report.games >= 3, "{report:?}");
    assert_eq!(*asked.lock().unwrap(), 1, "asked once");
    assert_eq!(report.art_missing, 0, "not recorded as missing: {report:?}");
    assert!(
        report.errors.iter().any(|e| e.contains("not asked again")),
        "{:?}",
        report.errors
    );
    assert!(report.errors.len() <= 3, "listed once: {:?}", report.errors);
}

/// DOS and ScummVM games get metadata and box art from libretro's own
/// `DOS.dat` and `ScummVM.dat`: a DOS game by its program's CRC32 (named
/// otherwise by you), a ScummVM folder by its game id. Always on temp
/// folders.
#[test]
fn dos_and_scummvm_metadata_from_libretro_s_dats() {
    let tmp = tempfile::tempdir().unwrap();
    let incoming = tmp.path().join("incoming");
    let keen = incoming.join("KEEN");
    let sky = incoming.join("SKY");
    std::fs::create_dir_all(&keen).unwrap();
    std::fs::create_dir_all(&sky).unwrap();
    let exe = vec![3u8; 1500];
    std::fs::write(keen.join("KEEN1.EXE"), &exe).unwrap();
    let dnr: Vec<u8> = (0..80u8).collect();
    std::fs::write(sky.join("SKY.DNR"), &dnr).unwrap();
    let h = |d: &[u8]| romforge_core::hash::hash_stream(d, d.len() as u64).unwrap().raw;

    let mut lib = Library::open(tmp.path().join("lib.db")).unwrap();
    lib.scan(&incoming, Scope::All).unwrap();
    let row = lib
        .library_view()
        .unwrap()
        .rows
        .into_iter()
        .find(|r| r.title == "KEEN1.EXE")
        .unwrap();
    lib.identify_as(&row.id, "DOS", "My Keen").unwrap();
    lib.scummvm_import(
        format!(
            "scummvm (\n)\ngame (\n\tname \"sky\"\n\ttitle \"Beneath a Steel Sky\"\n\textra \"CD\"\n\trom ( name \"sky.dnr\" size 80 md5-5000 {} )\n)\n",
            h(&dnr).md5
        )
        .as_bytes(),
    )
    .unwrap();
    lib.scummvm_titles(b"clrmamepro (\n\tname \"ScummVM\"\n)\ngame (\n\tname \"Steel Sky Libretro\"\n\tcode \"sky\"\n\trom ( name \"sky.scummvm\" size 3 crc 00000000 )\n)\n")
        .unwrap();
    let rows = lib.library_view().unwrap().rows;
    let sky_row = rows
        .iter()
        .find(|r| r.system.as_deref() == Some("ScummVM"))
        .unwrap();
    assert_eq!(
        sky_row.title, "Steel Sky Libretro (CD)",
        "titled by libretro's name"
    );
    let keen_row = rows.iter().find(|r| r.title == "My Keen").unwrap();

    let mut files = HashMap::new();
    files.insert(
        "/dat/DOS.dat".to_owned(),
        format!(
            "clrmamepro (\n\tname \"DOS\"\n)\ngame (\n\tname \"Commander Keen\"\n\tgenre \"Platform\"\n\treleaseyear \"1990\"\n\tdeveloper \"id Software\"\n\trom ( name \"KEEN1.EXE\" size 1500 crc {} )\n)\n",
            h(&exe).crc32
        )
        .into_bytes(),
    );
    files.insert(
        "/dat/ScummVM.dat".to_owned(),
        b"clrmamepro (\n\tname \"ScummVM\"\n)\ngame (\n\tname \"Steel Sky Libretro\"\n\tdescription \"A robot and a city.\"\n\tdeveloper \"Revolution Software\"\n\tcode \"sky\"\n\trom ( name \"sky.scummvm\" size 3 crc 00000000 )\n)\n".to_vec(),
    );
    let png = b"\x89PNG\r\n\x1a\nfake".to_vec();
    files.insert(
        "/thumbs/DOS/Named_Boxarts/Commander%20Keen.png".to_owned(),
        png.clone(),
    );
    files.insert(
        "/thumbs/ScummVM/Named_Boxarts/Steel%20Sky%20Libretro.png".to_owned(),
        png,
    );
    let (base, log) = serve(files);
    let mut opts = EnrichOptions::new(tmp.path().join("cache"));
    opts.metadata_base = format!("{base}/meta");
    opts.dats_base = format!("{base}/dat");
    opts.thumbnails_base = format!("{base}/thumbs");
    opts.wikidata = None;
    opts.hasheous = None;
    let report = lib.enrich(&opts, |_| {}).unwrap();
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert_eq!(report.art_saved, 2, "{report:?} {:?}", log.lock().unwrap());

    let d = lib.game_detail(&keen_row.id).unwrap();
    assert_eq!(d.fields.get("genre").map(String::as_str), Some("Platform"));
    assert_eq!(d.fields.get("developer").map(String::as_str), Some("id Software"));
    assert!(d.art.contains_key("boxart"));
    let d = lib.game_detail(&sky_row.id).unwrap();
    assert_eq!(
        d.fields.get("description").map(String::as_str),
        Some("A robot and a city.")
    );
    assert_eq!(
        d.fields.get("developer").map(String::as_str),
        Some("Revolution Software")
    );
    assert!(d.art.contains_key("boxart"));
}
