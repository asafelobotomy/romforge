use super::*;
use crate::launch::{Ended, Playing, record_play};

fn ended(game: &str, started: u64, seconds: u64) -> Ended {
    Ended {
        playing: Playing {
            pid: 1,
            game: game.into(),
            system: "SNES".into(),
            emulator: "retroarch:snes9x".into(),
            started,
            skipped: Vec::new(),
            framegen: Default::default(),
        },
        seconds,
        code: Some(0),
        failed: false,
    }
}

#[test]
fn favourites_and_play_time_are_kept_per_game() {
    let lib = crate::Library::open_in_memory().unwrap();
    let conn = &lib.conn;
    set_favourite(conn, "SNES", "Mario", true).unwrap();
    set_favourite(conn, "SNES", "Zelda", true).unwrap();
    set_favourite(conn, "SNES", "Zelda", false).unwrap();
    for (game, at, secs) in [
        ("Mario", 100, 60),
        ("Zelda", 200, 30),
        ("Mario", 300, 120),
        ("Quick", 400, 3),
    ] {
        record_play(conn, &ended(game, at, secs)).unwrap();
    }
    let m = marks(conn).unwrap();
    assert_eq!(m.favourites, [("SNES".to_owned(), "Mario".to_owned())]);
    let played: Vec<_> = m
        .played
        .iter()
        .map(|p| (p.title.as_str(), p.seconds, p.sessions, p.last_played))
        .collect();
    assert_eq!(
        played,
        [("Mario", 180, 2, 300), ("Zelda", 30, 1, 200)],
        "latest first; a 3 s run isn't one"
    );
    assert_eq!(emulator(conn, "SNES", "Mario").unwrap(), None);
}

#[test]
fn hidden_games_and_platforms_are_kept_apart() {
    let lib = crate::Library::open_in_memory().unwrap();
    let conn = &lib.conn;
    set_hidden(conn, "SNES", "Mario", true).unwrap();
    set_hidden(conn, "SNES", "Zelda", true).unwrap();
    set_hidden(conn, "SNES", "Zelda", false).unwrap();
    set_platform_hidden(conn, "NES", true).unwrap();
    set_favourite(conn, "SNES", "Mario", true).unwrap();
    let m = marks(conn).unwrap();
    assert_eq!(m.hidden, [("SNES".to_owned(), "Mario".to_owned())]);
    assert_eq!(m.hidden_platforms, ["NES"]);
    assert_eq!(m.favourites.len(), 1, "a hidden game keeps its other marks");
    set_platform_hidden(conn, "NES", false).unwrap();
    assert!(marks(conn).unwrap().hidden_platforms.is_empty());
    assert!(set_platform_hidden(conn, "no such platform", true).is_err());
    assert!(set_hidden(conn, "SNES", "", true).is_err());
}

#[test]
fn a_status_is_one_of_three_and_can_be_cleared() {
    let lib = crate::Library::open_in_memory().unwrap();
    lib.set_status("snes", "Chrono Trigger", Some("playing")).unwrap();
    lib.set_status("snes", "EarthBound", Some("finished")).unwrap();
    lib.set_status("snes", "Chrono Trigger", Some("dropped")).unwrap();
    assert!(lib.set_status("snes", "EarthBound", Some("done")).is_err());
    assert_eq!(
        lib.marks().unwrap().status,
        [
            (
                "snes".to_owned(),
                "Chrono Trigger".to_owned(),
                "dropped".to_owned()
            ),
            ("snes".to_owned(), "EarthBound".to_owned(), "finished".to_owned()),
        ]
    );
    lib.set_status("snes", "Chrono Trigger", None).unwrap();
    assert_eq!(lib.marks().unwrap().status.len(), 1);
}
