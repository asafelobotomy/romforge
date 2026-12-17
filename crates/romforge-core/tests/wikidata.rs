//! Wikidata enrichment against a local stand-in for the SPARQL endpoint.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use romforge_core::enrich::EnrichOptions;
use romforge_core::{Library, Scope};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

fn uri(q: &str) -> String {
    format!(r#"{{"type":"uri","value":"http://www.wikidata.org/entity/{q}"}}"#)
}

fn lit(v: &str) -> String {
    format!(r#"{{"type":"literal","value":"{v}"}}"#)
}

/// Answers SPARQL queries by what they ask for; records each query. While
/// `busy` is set, detail queries get a 429 with a long Retry-After.
fn serve(busy: Arc<AtomicBool>) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let host = format!("http://{}", listener.local_addr().unwrap());
    let base = format!("{host}/sparql");
    let log = Arc::new(Mutex::new(Vec::new()));
    let seen = log.clone();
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
            let target = line.split_whitespace().nth(1).unwrap_or("").to_owned();
            // Wikipedia's API (the descriptions after Wikidata): no articles,
            // so the tests never reach the real one.
            if target.starts_with("/w/api.php") {
                let body = br#"{"batchcomplete":true,"query":{"pages":[]}}"#;
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(body);
                let _ = stream.flush();
                continue;
            }
            // A studio's logo, as Commons serves a thumbnail.
            if target.starts_with("/img/") {
                let body = b"\x89PNG\r\n\x1a\nlogo";
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(body);
                let _ = stream.flush();
                continue;
            }
            let query = target
                .split_once("query=")
                .map(|(_, q)| percent_decode(q))
                .unwrap_or_default();
            seen.lock().unwrap().push(query.clone());
            if busy.load(Ordering::SeqCst) && query.contains("schema:about") {
                let _ = write!(
                    stream,
                    "HTTP/1.1 429 Too Many Requests\r\nRetry-After: 1000\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
                let _ = stream.flush();
                continue;
            }
            let rows: Vec<String> = if query.contains("wikibase:mwapi") {
                // Game Boy games found by search: one exact match, one
                // ambiguous pair.
                vec![
                    format!(
                        r#"{{"g":{},"label":{},"date":{}}}"#,
                        uri("Q100"),
                        lit("Test GB"),
                        lit("1990-01-01T00:00:00Z")
                    ),
                    format!(
                        r#"{{"g":{},"label":{},"alias":{}}}"#,
                        uri("Q201"),
                        lit("Shared Hash Classic"),
                        lit("Shared Hash (Rev A)")
                    ),
                    format!(
                        r#"{{"g":{},"label":{},"alias":{}}}"#,
                        uri("Q202"),
                        lit("Shared Hash Deluxe"),
                        lit("Shared Hash (Rev A)")
                    ),
                ]
            } else if query.contains("schema:about") {
                vec![
                    format!(
                        r#"{{"g":{},"p":{},"v":{},"vLabel":{}}}"#,
                        uri("Q100"),
                        r#"{"type":"uri","value":"http://www.wikidata.org/prop/direct/P178"}"#,
                        uri("Q9"),
                        lit("Test Studio")
                    ),
                    format!(
                        r#"{{"g":{},"p":{},"v":{},"vLabel":{}}}"#,
                        uri("Q100"),
                        r#"{"type":"uri","value":"http://www.wikidata.org/prop/direct/P11688"}"#,
                        lit("4242"),
                        lit("4242")
                    ),
                    format!(
                        r#"{{"g":{},"p":{},"v":{},"vLabel":{}}}"#,
                        uri("Q100"),
                        lit("series"),
                        uri("Q500"),
                        lit("Test Saga")
                    ),
                    format!(
                        r#"{{"g":{},"p":{},"v":{},"vLabel":{}}}"#,
                        uri("Q100"),
                        r#"{"type":"uri","value":"http://www.wikidata.org/prop/direct/P1733"}"#,
                        lit("12345"),
                        lit("12345")
                    ),
                    format!(
                        r#"{{"g":{},"p":{},"v":{}}}"#,
                        uri("Q100"),
                        lit("series_ordinal"),
                        lit("2")
                    ),
                    format!(
                        r#"{{"g":{},"p":{},"v":{}}}"#,
                        uri("Q100"),
                        lit("wikipedia"),
                        lit("Test GB (video game)")
                    ),
                ]
            } else if query.contains("pq:P2868") {
                // Its remake, on GOG.
                vec![format!(
                    r#"{{"g":{},"r":{},"rLabel":{},"how":{},"gog":{},"roles":{},"date":{}}}"#,
                    uri("Q100"),
                    uri("Q150"),
                    lit("Test GB Remake"),
                    lit("based"),
                    lit("game/test_gb_remake"),
                    lit("http://www.wikidata.org/entity/Q4393107"),
                    lit("2020-01-01T00:00:00Z")
                )]
            } else if query.contains("wdt:P154") {
                vec![format!(
                    r#"{{"e":{},"logo":{}}}"#,
                    uri("Q9"),
                    format!(
                        r#"{{"type":"uri","value":"{host}/img/Special:FilePath/Test%20Studio%20logo.svg"}}"#
                    )
                )]
            } else if query.contains("GROUP BY ?s ?m") {
                vec![
                    format!(
                        r#"{{"s":{},"m":{},"mLabel":{},"ord":{},"first":{}}}"#,
                        uri("Q500"),
                        uri("Q99"),
                        lit("Test Zero"),
                        lit("1"),
                        lit("1988-05-01T00:00:00Z")
                    ),
                    format!(
                        r#"{{"s":{},"m":{},"mLabel":{},"ord":{},"first":{}}}"#,
                        uri("Q500"),
                        uri("Q100"),
                        lit("Test GB"),
                        lit("2"),
                        lit("1990-01-01T00:00:00Z")
                    ),
                    format!(
                        r#"{{"s":{},"m":{},"mLabel":{},"ord":{},"first":{}}}"#,
                        uri("Q500"),
                        uri("Q101"),
                        lit("Test GB 2"),
                        lit("3"),
                        lit("1993-02-01T00:00:00Z")
                    ),
                ]
            } else {
                Vec::new()
            };
            let body = format!(r#"{{"results":{{"bindings":[{}]}}}}"#, rows.join(","));
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/sparql-results+json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.flush();
            let mut sink = [0u8; 1];
            let _ = stream.read(&mut sink);
        }
    });
    (base, log)
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap_or(b'?'));
            i += 3;
        } else {
            out.push(if b[i] == b'+' { b' ' } else { b[i] });
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn library(endpoint: &str) -> (Library, EnrichOptions, tempfile::TempDir) {
    let mut lib = Library::open_in_memory().unwrap();
    lib.import_dat(fixtures().join("dats/gb.dat"), None).unwrap();
    lib.scan(fixtures().join("roms/gb"), Scope::All).unwrap();
    let cache = tempfile::tempdir().unwrap();
    let mut opts = EnrichOptions::new(cache.path());
    opts.art = Vec::new();
    // No libretro: point its base at nothing so only Wikidata answers.
    opts.metadata_base = format!("{endpoint}/none");
    opts.softlist_base = opts.metadata_base.clone();
    opts.hasheous = None;
    opts.wikidata = Some(endpoint.to_owned());
    opts.wikipedia = endpoint.trim_end_matches("/sparql").to_owned();
    (lib, opts, cache)
}

fn searches(log: &[String]) -> Vec<&String> {
    log.iter().filter(|q| q.contains("wikibase:mwapi")).collect()
}

#[test]
fn matches_fills_and_lists_the_series() {
    let (endpoint, log) = serve(Arc::default());
    let (mut lib, opts, _cache) = library(&endpoint);

    let report = lib.enrich(&opts, |_| {}).unwrap();
    let w = report.wikidata.expect("Wikidata ran");
    assert!(w.errors.is_empty(), "{:?}", w.errors);
    assert_eq!(w.matched, 1, "{w:?}");
    assert!(
        w.ambiguous >= 1,
        "Shared Hash (Rev A) has two equal candidates: {w:?}"
    );

    // Only the library's titles are looked up, all in one query, on the
    // Game Boy's item.
    let all = log.lock().unwrap().clone();
    let asked = searches(&all);
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert!(
        asked[0].contains("\"test gb haswbstatement:P400=Q186437 haswbstatement:P31=Q7889|P31=Q60997816\""),
        "{}",
        asked[0]
    );

    let v = lib.library_view().unwrap();
    let id = &v.rows.iter().find(|r| r.title == "Test GB").unwrap().id;
    let d = lib.game_detail(id).unwrap();
    assert_eq!(d.fields.get("developer").map(String::as_str), Some("Test Studio"));
    assert_eq!(d.fields.get("wikidata").map(String::as_str), Some("Q100"));
    // Who made it, with the studio's logo from Commons.
    assert_eq!(d.credits.len(), 1, "{:?}", d.credits);
    let c = &d.credits[0];
    assert_eq!(
        (c.role.as_str(), c.name.as_str(), c.qid.as_str()),
        ("developer", "Test Studio", "Q9")
    );
    assert_eq!(c.kind.as_deref(), Some("logo"));
    let pic = c.picture.as_deref().expect("fetched");
    assert!(pic.ends_with("Q9.png"), "{pic}");
    assert_eq!(
        c.source.as_deref(),
        Some("https://commons.wikimedia.org/wiki/File:Test%20Studio%20logo.svg")
    );
    let titles: Vec<&str> = d.series.iter().map(|s| s.title.as_str()).collect();
    assert_eq!(titles, ["Test Zero", "Test GB", "Test GB 2"], "in series order");
    assert!(d.series[1].current && d.series[1].in_library);
    assert!(!d.series[0].in_library);
    let moby = d.links.iter().find(|l| l.label == "MobyGames").unwrap();
    assert!(moby.direct && moby.url == "https://www.mobygames.com/game/4242/");
    // On Steam itself, on GOG as a remake.
    let stores: Vec<(&str, &str, &str)> = d
        .stores
        .iter()
        .map(|l| (l.store.as_str(), l.kind.as_str(), l.url.as_str()))
        .collect();
    assert_eq!(
        stores,
        [
            ("steam", "original", "https://store.steampowered.com/app/12345/"),
            ("gog", "remake", "https://www.gog.com/en/game/test_gb_remake"),
        ]
    );
    let row = v.rows.iter().find(|r| r.title == "Test GB").unwrap();
    let badges: Vec<(&str, &[String])> = row
        .stores
        .iter()
        .map(|b| (b.store.as_str(), &b.kinds[..]))
        .collect();
    assert_eq!(
        badges,
        [
            ("steam", &["original".to_owned()][..]),
            ("gog", &["remake".to_owned()][..])
        ]
    );
    let wiki = d.links.iter().find(|l| l.label == "Wikipedia").unwrap();
    assert_eq!(wiki.url, "https://en.wikipedia.org/wiki/Test_GB_(video_game)");

    // A second run asks Wikidata only for details and series, not for
    // candidates again (the matches are settled).
    let before = log.lock().unwrap().len();
    lib.enrich(&opts, |_| {}).unwrap();
    let again: Vec<String> = log.lock().unwrap()[before..].to_vec();
    assert!(searches(&again).is_empty(), "{again:?}");
    assert!(again.iter().any(|q| q.contains("schema:about")), "{again:?}");

    // With refresh, every title is searched again.
    let before = log.lock().unwrap().len();
    let mut fresh = opts.clone();
    fresh.refresh = true;
    lib.enrich(&fresh, |_| {}).unwrap();
    let again: Vec<String> = log.lock().unwrap()[before..].to_vec();
    assert_eq!(searches(&again).len(), 1, "{again:?}");
}

#[test]
fn a_rate_limit_stops_the_run_and_the_next_one_resumes() {
    let busy = Arc::new(AtomicBool::new(true));
    let (endpoint, log) = serve(busy.clone());
    let (mut lib, opts, _cache) = library(&endpoint);

    let w = lib.enrich(&opts, |_| {}).unwrap().wikidata.unwrap();
    assert_eq!(w.matched, 1, "the match is kept: {w:?}");
    assert!(
        w.errors
            .iter()
            .any(|e| e.contains("rate limiting") && e.contains("17 minutes")),
        "{:?}",
        w.errors
    );
    let all = log.lock().unwrap().clone();
    assert!(
        !all.iter().any(|q| q.contains("GROUP BY ?s ?m")),
        "nothing more is asked after the 429: {all:?}"
    );
    let v = lib.library_view().unwrap();
    let id = v.rows.iter().find(|r| r.title == "Test GB").unwrap().id.clone();
    assert!(!lib.game_detail(&id).unwrap().fields.contains_key("developer"));

    // Later: no new search, but the details of the match made before.
    busy.store(false, Ordering::SeqCst);
    let before = log.lock().unwrap().len();
    let w = lib.enrich(&opts, |_| {}).unwrap().wikidata.unwrap();
    assert!(w.errors.is_empty(), "{:?}", w.errors);
    let again: Vec<String> = log.lock().unwrap()[before..].to_vec();
    assert!(searches(&again).is_empty(), "{again:?}");
    let d = lib.game_detail(&id).unwrap();
    assert_eq!(d.fields.get("developer").map(String::as_str), Some("Test Studio"));
}
