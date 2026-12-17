//! Metadata sources step 4: Switch has no DAT; blawar/titledb's eShop
//! listings name an NSP in Search by the title ID its ticket gives, and
//! Enrich fills the game's fields and eShop pictures by that ID. Never
//! verified (house rule 8). titledb is served here by a local server.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;

use romforge_core::enrich::EnrichOptions;
use romforge_core::nx::pfs::{Kind, NewEntry, header};
use romforge_core::nx::titledb;
use romforge_core::view::RowStatus;
use romforge_core::{Library, Scope};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nfake";

/// Serves US.en.json and one picture; everything else is 404.
fn serve() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let host = base.clone();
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
            let target = first.split_whitespace().nth(1).unwrap_or("/");
            let body: Option<Vec<u8>> = match target {
                "/tdb/US.en.json" => Some(
                    format!(
                        r#"{{"70010000000025": {{"id": "01007EF00011E000",
                          "name": "The Legend of Zelda\u2122: Breath of the Wild", "publisher": "Nintendo",
                          "releaseDate": 20170303, "description": "Step into a world of discovery.",
                          "category": ["Adventure", "Action"], "numberOfPlayers": 1, "isDemo": false,
                          "iconUrl": "{host}/img/icon.png", "bannerUrl": null, "screenshots": null}}}}"#
                    )
                    .into_bytes(),
                ),
                "/img/icon.png" => Some(PNG.to_vec()),
                _ => None,
            };
            let status = if body.is_some() { "200 OK" } else { "404 Not Found" };
            let body = body.unwrap_or_default();
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(&body);
        }
    });
    base
}

/// An NSP whose ticket names the update of Breath of the Wild.
fn nsp() -> Vec<u8> {
    let names = [
        "0123456789abcdef0123456789abcdef.nca",
        "01007ef00011e8000000000000000008.tik",
    ];
    let files: Vec<NewEntry> = names
        .iter()
        .map(|n| NewEntry {
            name: (*n).into(),
            size: 16,
            hashed: 0,
            sha256: [0; 32],
        })
        .collect();
    let mut out = header(Kind::Pfs0, &files, 0x20);
    out.extend_from_slice(&[7u8; 32]);
    out
}

#[test]
fn an_nsp_is_named_by_its_title_id_and_enriched_from_the_eshop() {
    let tmp = tempfile::tempdir().unwrap();
    let (roms, cache) = (tmp.path().join("roms"), tmp.path().join("cache"));
    std::fs::create_dir(&roms).unwrap();
    std::fs::write(roms.join("zelda botw.nsp"), nsp()).unwrap();
    let base = serve();

    let mut errors = Vec::new();
    let index = titledb::refresh(&cache, &format!("{base}/tdb"), true, &mut errors).unwrap();
    // GB.en and JP.ja aren't served: said, and the rest still stored.
    assert_eq!(errors.len(), 2, "{errors:?}");
    let mut lib = Library::open_in_memory().unwrap();
    assert_eq!(lib.store_titledb("Nintendo Switch", &index).unwrap(), 1);

    lib.scan(&roms, Scope::All).unwrap();
    let q = lib.search_queue(None).unwrap();
    let s = q[0].suggestion.clone().expect("a suggestion");
    assert_eq!(s.title, "The Legend of Zelda: Breath of the Wild", "{s:?}");
    assert!(s.evidence.iter().any(|e| e.kind == "serial" && e.agrees), "{s:?}");
    lib.identify_as(&q[0].row_id, "Nintendo Switch", &s.title)
        .unwrap();

    let mut opts = EnrichOptions::new(&cache);
    opts.metadata_base = format!("{base}/none");
    opts.softlist_base = opts.metadata_base.clone();
    opts.hasheous = None;
    opts.dats_base = format!("{base}/none");
    opts.thumbnails_base = format!("{base}/none");
    opts.titledb_base = format!("{base}/tdb");
    opts.wikidata = None;
    opts.art = vec![romforge_core::enrich::ArtKind::Icon];
    let report = lib.enrich(&opts, |_| {}).unwrap();
    assert_eq!(report.titledb_games, 1, "{report:?}");

    let row = lib
        .library_view()
        .unwrap()
        .rows
        .into_iter()
        .find(|r| r.title == s.title)
        .unwrap();
    assert_ne!(row.status, RowStatus::Verified);
    let d = lib.game_detail(&row.id).unwrap();
    assert_eq!(
        d.fields.get("publisher").map(String::as_str),
        Some("Nintendo"),
        "{d:?}"
    );
    assert_eq!(
        d.fields.get("genre").map(String::as_str),
        Some("Adventure, Action")
    );
    assert_eq!(d.fields.get("releaseyear").map(String::as_str), Some("2017"));
    assert_eq!(
        d.art_sources.get("icon").map(String::as_str),
        Some("titledb"),
        "{d:?}"
    );
}
