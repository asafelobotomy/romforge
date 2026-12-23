use super::*;
use crate::steam::tests::steam;

fn game(title: &str, art: Option<&Path>) -> SteamGame {
    SteamGame {
        system: "snes".into(),
        title: title.into(),
        name: title.into(),
        boxart: art.map(Path::to_path_buf),
        ..SteamGame::default()
    }
}

#[test]
fn the_play_argument_survives_any_title() {
    for title in ["Chrono Trigger", "Pokémon: \"Gold\" 100%", "a:b c"] {
        let arg = play_arg("snes", title);
        assert!(!arg.contains([' ', '"', '\'']), "{arg}");
        assert_eq!(parse_play(&arg), Some(("snes".into(), title.into())));
    }
    assert_eq!(play_arg("snes", "A B"), "--play=snes:A%20B");
    for bad in [
        "--play=",
        "--play=snes",
        "--play=snes:",
        "--play=snes:%zz",
        "--fullscreen",
    ] {
        assert_eq!(parse_play(bad), None, "{bad}");
    }
}

#[test]
fn chosen_games_are_added_kept_and_taken_out_beside_other_shortcuts() {
    let (t, root) = steam();
    let start = Start::app(Path::new("/opt/romforge-app"));
    let cover = t.path().join("cover.jpg");
    std::fs::write(&cover, b"jpg").unwrap();
    let games = [game("Chrono Trigger", Some(&cover)), game("EarthBound", None)];

    assert!(
        sync_unless(&root, "1234", &start, &games, true).is_err(),
        "Steam runs"
    );
    let planned = plan(&root, "1234", &start, &games).unwrap();
    assert_eq!(planned.add, ["Chrono Trigger", "EarthBound"]);
    assert_eq!((planned.others, count(&root, "1234")), (1, 0));

    let done = sync_unless(&root, "1234", &start, &games, false).unwrap();
    assert_eq!(done, planned);
    let all = entries(&load(&done.shortcuts).unwrap());
    assert_eq!(all.len(), 3);
    assert_eq!(vdf::get_str(&all[0], "AppName"), Some("Lutris"));
    assert_eq!(
        vdf::get_str(&all[0], "sortas"),
        Some("lutris"),
        "theirs is untouched"
    );
    assert_eq!(
        vdf::get_str(&all[1], "LaunchOptions"),
        Some("--fullscreen --play=snes:Chrono%20Trigger")
    );
    let id = app_id("\"/opt/romforge-app\"", "Chrono Trigger");
    let g = grid(&root, "1234");
    assert!(g.join(format!("{id}p.jpg")).is_file() && g.join(format!("{id}.jpg")).is_file());

    // One taken out, one kept as Steam has it by now, one new.
    let games = [game("EarthBound", None), game("Secret of Mana", None)];
    let done = sync_unless(&root, "1234", &start, &games, false).unwrap();
    assert_eq!(
        (done.add, done.keep, done.remove),
        (
            vec!["Secret of Mana".to_owned()],
            vec!["EarthBound".to_owned()],
            vec!["Chrono Trigger".to_owned()]
        )
    );
    assert!(!g.join(format!("{id}p.jpg")).exists(), "its art goes with it");
    assert_eq!(count(&root, "1234"), 2);

    // None chosen: only theirs is left; and nothing to do writes nothing.
    sync_unless(&root, "1234", &start, &[], false).unwrap();
    let all = entries(&load(&done.shortcuts).unwrap());
    assert_eq!(all.len(), 1);
    let again = sync_unless(&root, "1234", &start, &[], false).unwrap();
    assert!(again.add.is_empty() && again.remove.is_empty());
    assert!(plan(&root, "9999", &start, &[]).is_err(), "no such user");
}
