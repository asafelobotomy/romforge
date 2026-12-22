//! Two sources of pictures that need no title: PlayStation covers by serial,
//! and what a game's own file carries. Against a local stand-in server.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::{Arc, Mutex};

use romforge_core::enrich::{ArtKind, EnrichOptions, EnrichReport};
use romforge_core::{Library, Scope};

/// Serves a picture for paths ending in one of `have`; logs what is asked.
fn serve(have: &'static [&'static str]) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let log = Arc::new(Mutex::new(Vec::new()));
    let seen = log.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let mut h = String::new();
            while reader.read_line(&mut h).unwrap_or(0) > 2 {
                h.clear();
            }
            let path = line.split_whitespace().nth(1).unwrap_or("/").to_owned();
            let (status, body): (_, &[u8]) = if have.iter().any(|p| path.ends_with(p)) {
                ("200 OK", b"\x89PNG\r\n\x1a\nfake")
            } else {
                ("404 Not Found", b"no")
            };
            seen.lock().unwrap().push(path);
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(body);
        }
    });
    (base, log)
}

/// A library holding one game of `system`, matched by a DAT with `serial`.
fn library(dir: &Path, system: &str, dat: &str, file: &str, data: &[u8], serial: &str) -> Library {
    let roms = dir.join("roms");
    std::fs::create_dir(&roms).unwrap();
    std::fs::write(roms.join(file), data).unwrap();
    let h = romforge_core::hash::hash_stream(data, data.len() as u64)
        .unwrap()
        .raw;
    let xml = format!(
        r#"<datafile><header><name>{dat}</name></header><game name="Game (USA)"><serial>{serial}</serial><rom name="{file}" size="{}" crc="{}" md5="{}" sha1="{}"/></game></datafile>"#,
        h.size, h.crc32, h.md5, h.sha1
    );
    std::fs::write(dir.join("a.dat"), xml).unwrap();
    let mut lib = Library::open_in_memory().unwrap();
    lib.import_dat(dir.join("a.dat"), Some(system)).unwrap();
    lib.scan(&roms, Scope::All).unwrap();
    lib
}

fn options(cache: &Path, base: &str) -> EnrichOptions {
    let mut opts = EnrichOptions::new(cache);
    opts.metadata_base = format!("{base}/none");
    opts.softlist_base = opts.metadata_base.clone();
    opts.dats_base = opts.metadata_base.clone();
    opts.pcsx2_url = opts.metadata_base.clone();
    opts.thumbnails_base = format!("{base}/thumbs");
    opts.sources.pscovers = format!("{base}/covers");
    opts.sources.gametdb = format!("{base}/gametdb");
    opts.wikidata = None;
    opts.hasheous = None;
    opts
}

fn source(lib: &Library, kind: &str) -> Option<String> {
    let row = lib.library_view().unwrap().rows[0].id.clone();
    lib.game_detail(&row).unwrap().art_sources.get(kind).cloned()
}

#[test]
fn playstation_covers_come_by_serial_after_libretro() {
    let tmp = tempfile::tempdir().unwrap();
    let mut lib = library(
        tmp.path(),
        "PlayStation",
        "Sony - PlayStation",
        "Game (USA).bin",
        &[5u8; 4096],
        "SLUS-00707",
    );
    let (base, log) = serve(&["Named_Boxarts/Game%20(USA).png", "3d/SLUS-00707.png"]);
    let mut opts = options(&tmp.path().join("cache"), &base);
    opts.art = vec![ArtKind::Boxart, ArtKind::Box3d];
    let r: EnrichReport = lib.enrich(&opts, |_| {}).unwrap();
    assert_eq!(r.art_saved, 2, "{r:?}");
    assert_eq!(source(&lib, "boxart").as_deref(), Some("libretro"));
    assert_eq!(source(&lib, "box3d").as_deref(), Some("pscovers"));
    let covers = |log: &Arc<Mutex<Vec<String>>>| -> Vec<String> {
        let l = log.lock().unwrap();
        l.iter().filter(|p| p.starts_with("/covers/")).cloned().collect()
    };
    assert_eq!(
        covers(&log),
        ["/covers/psx-covers/main/covers/3d/SLUS-00707.png"],
        "the box libretro has isn't asked for"
    );
    lib.enrich(&opts, |_| {}).unwrap();
    assert_eq!(covers(&log).len(), 1, "asked once");
}

#[test]
fn a_game_s_own_icon_is_kept_offered_and_can_be_picked_again() {
    let tmp = tempfile::tempdir().unwrap();
    let mut card = vec![0u8; 0x2000];
    card[0x68..0x6C].copy_from_slice(&0x1000u32.to_le_bytes());
    card[0x1000] = 1;
    card[0x1020] = 0x11;
    let mut lib = library(
        tmp.path(),
        "Nintendo DS",
        "Nintendo - Nintendo DS",
        "Game (USA).nds",
        &card,
        "",
    );
    let (base, _) = serve(&[]);
    let mut opts = options(&tmp.path().join("cache"), &base);
    opts.art = vec![ArtKind::Icon];
    let r = lib.enrich(&opts, |_| {}).unwrap();
    assert_eq!((r.art_saved, r.art_missing), (1, 0), "{r:?}");
    assert_eq!(source(&lib, "icon").as_deref(), Some("gamefile"));

    let row = lib.library_view().unwrap().rows[0].id.clone();
    let c = lib.art_choices(&opts, &row, ArtKind::Icon).unwrap();
    assert_eq!(c.choices.len(), 1, "{c:?}");
    assert!(c.choices[0].current && Path::new(&c.choices[0].preview).is_file());
    let (url, from) = (c.choices[0].url.clone(), c.choices[0].source.clone());
    lib.choose_art(&opts, &row, ArtKind::Icon, &url, &from).unwrap();
    std::fs::remove_file(tmp.path().join("roms/Game (USA).nds")).unwrap();
    let e = lib.choose_art(&opts, &row, ArtKind::Icon, &url, &from);
    assert!(e.unwrap_err().to_string().contains("isn't there"));
}
