//! The parallel DAT download path, offline: its sources point at a
//! stand-in server on 127.0.0.1 instead of libretro's and Redump's.

mod common;

use romforge_core::Library;
use romforge_core::fetch::Source;
use romforge_core::job::Cancel;

fn dat(name: &str, game: &str) -> Vec<u8> {
    format!(
        "clrmamepro ( name \"{name}\" )\n\
         game ( name \"{game}\" rom ( name \"{game}.bin\" size 4 crc 01020304 sha1 0102030405060708090a0b0c0d0e0f1011121314 ) )\n"
    )
    .into_bytes()
}

/// A source at `base` + `path`, as the download path takes them.
fn at(base: &str, path: &str) -> Source {
    Source::Url(Box::leak(format!("{base}{path}").into_boxed_str()))
}

#[test]
fn sources_download_together_and_import_in_order() {
    let (base, log) = common::serve::serve(|path| match path {
        "/snes.dat" => Some(dat("Nintendo - Super Nintendo Entertainment System", "Alpha")),
        "/gb.dat" => Some(dat("Nintendo - Game Boy", "Beta")),
        "/nes.dat" => Some(dat("Nintendo - Nintendo Entertainment System", "Gamma")),
        "/page" => Some(b"<!DOCTYPE html><html>sign in</html>".to_vec()),
        _ => None,
    });
    let sources = [
        ("SNES", at(&base, "/snes.dat")),
        ("Game Boy", at(&base, "/gb.dat")),
        ("SNES", at(&base, "/page")),
        ("NES", at(&base, "/missing.dat")),
        ("NES", at(&base, "/nes.dat")),
    ];
    let mut lib = Library::open_in_memory().unwrap();
    let mut results = Vec::new();
    let mut last = None;
    let stopped = lib
        .download_sources_with(
            &sources,
            &Cancel::default(),
            |s| last = Some((s.done, s.total)),
            |key, _, r| results.push((key, r.map(|d| d.len()).map_err(|e| e.to_string()))),
        )
        .unwrap();
    assert!(!stopped);
    let keys: Vec<&str> = results.iter().map(|(k, _)| *k).collect();
    assert_eq!(keys, ["SNES", "Game Boy", "SNES", "NES", "NES"], "in order");
    assert_eq!(results[0].1, Ok(1));
    assert_eq!(results[1].1, Ok(1));
    assert!(
        results[2].1.as_ref().is_err_and(|e| e.contains("web page")),
        "{:?}",
        results[2]
    );
    assert!(results[3].1.is_err(), "a 404 fails that source alone");
    assert_eq!(results[4].1, Ok(1));
    assert_eq!(last, Some((5000, 5000)), "the bar ends full");
    assert!(lib.has_dats().unwrap());
    assert_eq!(log.lock().unwrap().len(), 5);

    // Again: each server says its DAT is unchanged (304), so nothing is
    // downloaded or imported again, and each counts as unchanged.
    let mut again = Vec::new();
    lib.download_sources_with(
        &sources,
        &Cancel::default(),
        |_| {},
        |key, _, r| {
            again.push((
                key,
                r.map(|d| d.iter().all(|d| d.unchanged))
                    .map_err(|e| e.to_string()),
            ))
        },
    )
    .unwrap();
    assert_eq!(again[0], ("SNES", Ok(true)));
    assert_eq!(again[4], ("NES", Ok(true)));
    let asked = log.lock().unwrap().clone();
    assert!(asked.contains(&"/snes.dat 304".to_owned()), "{asked:?}");
    assert!(asked.contains(&"/nes.dat 304".to_owned()), "{asked:?}");
    let log_len = asked.len();

    // Stopped before it starts: nothing more is asked for.
    let cancel = Cancel::new();
    cancel.cancel();
    let stopped = lib
        .download_sources_with(&sources, &cancel, |_| {}, |_, _, _| panic!("nothing runs"))
        .unwrap();
    assert!(stopped);
    assert_eq!(log.lock().unwrap().len(), log_len);
}
