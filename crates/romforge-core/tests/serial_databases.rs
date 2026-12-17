//! Metadata sources step 5: PCSX2's GameIndex (fetched, here from a local
//! server) gives a PlayStation 2 game its native title and compatibility;
//! DuckStation's gamedb, a database the user downloads, fills what nothing
//! else had for a PlayStation game. Both by the serial the game's DAT has.
//! Step 6: Hasheous fills what is still empty by the game's SHA1, and its
//! answers are kept.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;

use romforge_core::enrich::EnrichOptions;
use romforge_core::extdb::{self, ExtDb};
use romforge_core::{Library, Scope};

static HITS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

const GAME_INDEX: &str =
    "SLPM-65001:\n  name: \"決戦\"\n  name-en: \"Kessen\"\n  region: \"NTSC-J\"\n  compat: 5\n";

const GAMEDB: &str = r#"SCUS-94163:
  name: "Final Fantasy VII (Disc 1)"
  compatibility:
    rating: NoIssues
  controllers:
    - DigitalController
    - AnalogController
  metadata:
    publisher: "Sony / Squaresoft"
    developer: "Squaresoft"
    releaseDate: "1997-09-07"
    genre: "RPG"
    maxPlayers: 1
    vibration: true
"#;

const HASHEOUS: &str = r#"{"name": "Kessen", "publisher": {"name": "Koei"},
  "signature": {"game": {"year": "2000"}}, "metadata": [], "attributes": []}"#;

/// Serves GameIndex.yaml and Hasheous's answer for any SHA1; everything
/// else is 404.
fn serve() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut first = String::new();
            let _ = reader.read_line(&mut first);
            let mut h = String::new();
            while reader.read_line(&mut h).unwrap_or(0) > 2 {
                h.clear();
            }
            let target = first.split_whitespace().nth(1).unwrap_or("");
            let body: &[u8] = match target {
                "/GameIndex.yaml" => GAME_INDEX.as_bytes(),
                t if t.starts_with("/api/v1/Lookup/ByHash/sha1/") => {
                    HITS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    HASHEOUS.as_bytes()
                }
                _ => b"",
            };
            let found = !body.is_empty();
            let status = if found { "200 OK" } else { "404 Not Found" };
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(body);
        }
    });
    base
}

/// A one-file game of `system` with `serial`, its DAT and its file.
fn game(lib: &mut Library, tmp: &Path, system: &str, name: &str, serial: &str, fill: u8) {
    let roms = tmp.join("roms");
    std::fs::create_dir_all(&roms).unwrap();
    let data = vec![fill; 4096];
    let h = romforge_core::hash::hash_stream(&data[..], data.len() as u64)
        .unwrap()
        .raw;
    std::fs::write(roms.join(format!("{name}.iso")), &data).unwrap();
    let dat = format!(
        r#"<datafile><header><name>{system}</name></header>
  <game name="{name}"><serial>{serial}</serial><rom name="{name}.iso" size="{}" crc="{}" md5="{}" sha1="{}"/></game>
</datafile>"#,
        h.size, h.crc32, h.md5, h.sha1
    );
    let path = tmp.join(format!("{fill}.dat"));
    std::fs::write(&path, dat).unwrap();
    lib.import_dat(&path, None).unwrap();
}

#[test]
fn ps1_and_ps2_games_get_fields_by_serial() {
    let tmp = tempfile::tempdir().unwrap();
    let mut lib = Library::open_in_memory().unwrap();
    game(
        &mut lib,
        tmp.path(),
        "Sony - PlayStation 2",
        "Kessen (Japan)",
        "SLPM-65001",
        1,
    );
    game(
        &mut lib,
        tmp.path(),
        "Sony - PlayStation",
        "Final Fantasy VII (USA) (Disc 1)",
        "SCUS-94163",
        2,
    );
    lib.scan(tmp.path().join("roms"), Scope::All).unwrap();

    let dbs = tmp.path().join("databases");
    let yaml = tmp.path().join("gamedb.yaml");
    std::fs::write(&yaml, GAMEDB).unwrap();
    let info = extdb::import(ExtDb::DuckStation, &yaml, &dbs, "test", |_| {}).unwrap();
    assert_eq!(info.entries, Some(1));

    let base = serve();
    let mut opts = EnrichOptions::new(tmp.path().join("cache"));
    opts.metadata_base = format!("{base}/none");
    opts.softlist_base = opts.metadata_base.clone();
    opts.hasheous = Some(base.clone());
    opts.dats_base = opts.metadata_base.clone();
    opts.thumbnails_base = opts.metadata_base.clone();
    opts.pcsx2_url = format!("{base}/GameIndex.yaml");
    opts.wikidata = None;
    opts.art = Vec::new();
    opts.extdb = Some(dbs);
    let report = lib.enrich(&opts, |_| {}).unwrap();
    assert_eq!(report.pcsx2_games, 1, "{report:?}");
    // DuckStation's database fills last: both games still lacked fields
    // when Hasheous was asked.
    assert_eq!(report.hasheous_games, 2, "{report:?}");
    assert_eq!(HITS.load(std::sync::atomic::Ordering::SeqCst), 2);
    // Kept, and the games have a publisher and a year now: not asked again.
    lib.enrich(&opts, |_| {}).unwrap();
    assert_eq!(HITS.load(std::sync::atomic::Ordering::SeqCst), 2);

    let detail = |title: &str| {
        let row = lib
            .library_view()
            .unwrap()
            .rows
            .into_iter()
            .find(|r| r.title.starts_with(title))
            .unwrap_or_else(|| panic!("no {title}"));
        lib.game_detail(&row.id).unwrap()
    };
    let kessen = detail("Kessen");
    assert_eq!(
        kessen.fields.get("original_title").map(String::as_str),
        Some("決戦")
    );
    assert_eq!(
        kessen.fields.get("emulation").map(String::as_str),
        Some("PCSX2: Playable")
    );
    let ff7 = detail("Final Fantasy VII");
    assert_eq!(
        ff7.fields.get("developer").map(String::as_str),
        Some("Squaresoft"),
        "{ff7:?}"
    );
    assert_eq!(ff7.fields.get("analog").map(String::as_str), Some("1"));
    assert_eq!(
        ff7.field_sources.get("developer").map(String::as_str),
        Some("duckstation")
    );
}
