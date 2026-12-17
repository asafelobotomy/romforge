use super::*;

#[test]
fn cache_names_never_collide_or_overflow() {
    assert_eq!(cache_stem("Super Mario World (USA)"), "Super Mario World (USA)");
    assert_ne!(cache_stem("A: B"), cache_stem("A? B"));
    assert!(cache_stem("A: B").starts_with("A_ B ["));
    let long = "Ä".repeat(150);
    let stem = cache_stem(&long);
    assert!(stem.len() <= 211 && stem.ends_with(']'), "{stem}");
}

#[test]
fn thumbnail_names_and_urls() {
    assert_eq!(
        thumbnail_file("Pokemon - Ruby & Sapphire: X?"),
        "Pokemon - Ruby _ Sapphire_ X_.png"
    );
    let snes = systems::by_key("SNES").unwrap();
    assert_eq!(
        libretro_name(snes),
        Some("Nintendo - Super Nintendo Entertainment System")
    );
    assert_eq!(
        thumbnail_url(
            THUMBNAILS_BASE,
            libretro_name(snes).unwrap(),
            ArtKind::Boxart,
            "Super Mario World (USA)"
        )
        .as_deref(),
        Some(
            "https://thumbnails.libretro.com/Nintendo%20-%20Super%20Nintendo%20Entertainment%20System/Named_Boxarts/Super%20Mario%20World%20(USA).png"
        )
    );
    assert_eq!(
        thumbnail_url(THUMBNAILS_BASE, "x", ArtKind::Hero, "y"),
        None,
        "libretro has no heroes"
    );
    assert_eq!(image_ext(b"\xff\xd8\xff\xe0"), Some("jpg"));
    assert_eq!(image_ext(b"RIFF\0\0\0\0WEBPVP8 "), Some("webp"));
    assert_eq!(image_ext(b"<html>"), None);
    let psx = systems::by_key("PlayStation").unwrap();
    assert_eq!(libretro_name(psx), Some("Sony - PlayStation"));
}

/// A platform neither RetroArch theme draws gets romforge's own icon.
#[test]
fn own_icons_fill_what_retroarch_lacks() {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let host = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap_or(0) > 2 {
                line.clear();
            }
            let _ =
                stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        }
    });
    let tmp = tempfile::tempdir().unwrap();
    let from = IconSources {
        assets: &host,
        wikidata: &host,
        commons: &host,
        marks: &host,
    };
    let pc = systems::by_key("PC").unwrap();
    for theme in ["flatui", "systematic"] {
        let (got, err) = platform_icons(tmp.path(), &from, theme, &[pc]);
        assert!(err.is_none(), "{err:?}");
        let data = std::fs::read(&got["PC"]).unwrap();
        assert_eq!(image_ext(&data), Some("png"), "{theme}");
    }
}

/// A platform Commons has no logo of shows its Simple Icons mark, in its
/// colour; one with no mark either, romforge's own glyph.
#[test]
fn marks_and_glyphs_fill_what_commons_lacks() {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let host = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut first = String::new();
            let _ = reader.read_line(&mut first);
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap_or(0) > 2 {
                line.clear();
            }
            let body: &[u8] = if first.contains("/sparql") {
                br#"{"results":{"bindings":[]}}"#
            } else if first.contains("/sega.svg") {
                br#"<svg role="img" viewBox="0 0 24 24"><path d="M0 0h24"/></svg>"#
            } else {
                b""
            };
            let status = if body.is_empty() {
                "404 Not Found"
            } else {
                "200 OK"
            };
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(body);
        }
    });
    let tmp = tempfile::tempdir().unwrap();
    let from = IconSources {
        assets: &host,
        wikidata: &format!("{host}/sparql"),
        commons: &host,
        marks: &host,
    };
    let pico = systems::by_key("Sega Pico").unwrap();
    let arcade = systems::by_key("Arcade").unwrap();
    let (got, err) = platform_icons(tmp.path(), &from, "logo", &[pico, arcade]);
    assert!(err.is_none(), "{err:?}");
    let mark = std::fs::read_to_string(&got["Sega Pico"]).unwrap();
    assert!(mark.starts_with(r##"<svg fill="#0089CF" role="img""##), "{mark}");
    assert!(got["Arcade"].to_string_lossy().ends_with(".svg"));
    assert!(std::fs::read(&got["Arcade"]).unwrap().starts_with(b"<svg"));
}

/// libretro's year and month are one date: LaunchBox's day of another
/// date doesn't stay under them.
#[test]
fn libretros_date_takes_the_place_of_another_whole() {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let host = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut first = String::new();
            let _ = reader.read_line(&mut first);
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap_or(0) > 2 {
                line.clear();
            }
            let body = if first.contains("/releaseyear/") {
                "game ( name \"G\" releaseyear \"1991\" )\n"
            } else if first.contains("/releasemonth/") {
                "game ( name \"G\" releasemonth \"7\" )\n"
            } else {
                ""
            };
            let head = if body.is_empty() {
                "404 Not Found"
            } else {
                "200 OK"
            };
            let _ = write!(
                stream,
                "HTTP/1.1 {head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    let mut conn = crate::db::open_in_memory().unwrap();
    let gb = systems::by_key("Game Boy").unwrap();
    for (f, v) in [
        ("releaseyear", "1992"),
        ("releasemonth", "3"),
        ("releaseday", "15"),
    ] {
        put_field(&conn, gb.id, "G", f, v, "launchbox", false).unwrap();
    }
    let tmp = tempfile::tempdir().unwrap();
    let mut opts = EnrichOptions::new(tmp.path());
    opts.metadata_base = host;
    opts.softlist_base = opts.metadata_base.clone();
    opts.hasheous = None;
    let (game, crcs) = ("G".to_owned(), Vec::new());
    let mut report = EnrichReport::default();
    libretro_meta(
        &mut conn,
        &opts,
        gb,
        &gb.id,
        libretro_name(gb).unwrap(),
        &[(&game, &crcs)],
        &mut std::collections::HashSet::new(),
        &mut report,
        &mut |_| {},
    )
    .unwrap();
    let date: Vec<(String, String)> = conn
        .prepare(
            "SELECT field, value FROM game_meta WHERE title = 'G' AND field IN
             ('releaseyear', 'releasemonth', 'releaseday') ORDER BY field DESC",
        )
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let date: Vec<(&str, &str)> = date.iter().map(|(f, v)| (f.as_str(), v.as_str())).collect();
    assert_eq!(
        date,
        [("releaseyear", "1991"), ("releasemonth", "7")],
        "{:?}",
        report.errors
    );
}
