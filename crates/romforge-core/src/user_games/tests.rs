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
            filter: Default::default(),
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
    // Typed in another case: kept under the key the games carry, and a
    // row kept as typed before goes with it.
    set(conn, "nes", "", "hidden", Some("1")).unwrap();
    set_platform_hidden(conn, "nes", true).unwrap();
    assert_eq!(marks(conn).unwrap().hidden_platforms, ["NES"]);
    set_platform_hidden(conn, "nes", false).unwrap();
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

#[test]
fn collections_hold_games_or_a_saved_search() {
    let lib = crate::Library::open_in_memory().unwrap();
    lib.set_in_collection("Couch co-op", "snes", "Secret of Mana", true)
        .unwrap();
    lib.set_in_collection("Couch co-op", "n64", "Mario Kart 64", true)
        .unwrap();
    lib.create_collection("To finish", None).unwrap();
    lib.create_collection("Zelda", Some(" zelda -cd-i ")).unwrap();
    // Made again, a list keeps its games; a saved search takes the new filter.
    lib.create_collection("Couch co-op", None).unwrap();
    lib.create_collection("Zelda", Some("zelda")).unwrap();
    // A search isn't saved over the games picked by hand.
    assert!(lib.create_collection("Couch co-op", Some("mario")).is_err());
    assert!(lib.create_collection("  ", None).is_err());
    assert!(lib.set_in_collection("x", "", "Game", true).is_err());
    let all = lib.marks().unwrap().collections;
    let names: Vec<&str> = all.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Couch co-op", "To finish", "Zelda"]);
    assert_eq!(all[0].games.len(), 2);
    assert_eq!(all[2].search.as_deref(), Some("zelda"));
    lib.set_in_collection("Couch co-op", "n64", "Mario Kart 64", false)
        .unwrap();
    assert_eq!(lib.marks().unwrap().collections[0].games.len(), 1);
    lib.delete_collection("Couch co-op").unwrap();
    let left = lib.marks().unwrap().collections;
    assert_eq!(left.len(), 2);
    // Made again, it starts empty.
    lib.create_collection("Couch co-op", None).unwrap();
    assert!(lib.marks().unwrap().collections[0].games.is_empty());
}
