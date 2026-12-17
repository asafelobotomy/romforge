use super::*;
use crate::view::{store_badges, store_links, store_url};

fn row(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

fn hows(h: &[&str]) -> BTreeSet<String> {
    h.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn the_role_on_based_on_names_the_kind() {
    assert_eq!(
        kind_of(REMAKE, "video game", "Resident Evil 2", &hows(&["based"])),
        Some("remake")
    );
    assert_eq!(
        kind_of(
            REMASTER,
            "video game",
            "Final Fantasy VII Remake Intergrade",
            &hows(&["based"])
        ),
        Some("remaster"),
        "the role wins over the title"
    );
    assert_eq!(
        kind_of("", "video game", "Oddworld: New 'n' Tasty!", &hows(&["based"])),
        Some("version")
    );
    assert_eq!(
        kind_of("", "video game", "Grim Fandango Remastered", &hows(&["follows"])),
        Some("remaster")
    );
    assert_eq!(
        kind_of("", "video game", "Final Fantasy VII Rebirth", &hows(&["follows"])),
        None,
        "a sequel only follows"
    );
    assert_eq!(
        kind_of("", "video game", "Tony Hawk's Pro Skater HD", &hows(&["follows"])),
        Some("remaster")
    );
}

#[test]
fn rows_merge_per_game_and_item() {
    let g = "Q733992";
    let rows = vec![
        row(&[
            ("g", g),
            ("r", "Q54920200"),
            ("rLabel", "Resident Evil 2"),
            ("how", "based"),
            ("steam", "883710"),
            ("roles", &format!("http://www.wikidata.org/entity/{REMAKE}")),
            ("date", "2019-01-25T00:00:00Z"),
        ]),
        row(&[
            ("g", g),
            ("r", "Q54920200"),
            ("rLabel", "Resident Evil 2"),
            ("how", "derivative"),
            ("steam", "883710"),
        ]),
        // A film based on it has no store ID, so the query never gives
        // one; a sequel that only follows it is dropped.
        row(&[
            ("g", g),
            ("r", "Q5"),
            ("rLabel", "Resident Evil 3"),
            ("how", "follows"),
            ("steam", "952060"),
        ]),
    ];
    let out = collect(rows);
    let rel = &out[g];
    assert_eq!(rel.len(), 1, "{rel:?}");
    assert_eq!(
        rel[0],
        PcRelease {
            qid: "Q54920200".into(),
            title: "Resident Evil 2".into(),
            kind: "remake".into(),
            year: Some(2019),
            steam: vec!["883710".into()],
            gog: vec![],
        }
    );
}

#[test]
fn store_pages_and_badges() {
    assert_eq!(
        store_url("steam", "2280").as_deref(),
        Some("https://store.steampowered.com/app/2280/")
    );
    assert_eq!(
        store_url("gog", "game/doom_1993").as_deref(),
        Some("https://www.gog.com/en/game/doom_1993")
    );
    assert_eq!(store_url("steam", "abc"), None);

    // Day of the Tentacle: the original's item carries its Remastered's
    // IDs, so both badges are the remaster's.
    let remaster = PcRelease {
        qid: "Q23386871".into(),
        title: "Day of the Tentacle Remastered".into(),
        kind: "remaster".into(),
        year: Some(2016),
        steam: vec!["388210".into()],
        gog: vec!["game/day_of_the_tentacle_remastered".into()],
    };
    let mut fields = BTreeMap::new();
    fields.insert("steam_appid".to_owned(), "388210".to_owned());
    fields.insert(
        "gog_id".to_owned(),
        "game/day_of_the_tentacle_remastered".to_owned(),
    );
    fields.insert(
        PC_RELEASES.to_owned(),
        serde_json::to_string(&[remaster]).unwrap(),
    );
    let links = store_links("Day of the Tentacle", Some(1993), &fields);
    assert_eq!(links.len(), 2, "{links:?}");
    assert!(links.iter().all(|l| l.kind == "remaster" && l.year == Some(2016)));
    let badges = store_badges(&fields);
    assert_eq!(
        badges.iter().map(|b| b.store.as_str()).collect::<Vec<_>>(),
        ["steam", "gog"]
    );
    assert!(badges.iter().all(|b| b.kinds == ["remaster"]));

    // Doom: on both stores itself.
    let mut doom = BTreeMap::new();
    doom.insert("steam_appid".to_owned(), "2280".to_owned());
    doom.insert("gog_id".to_owned(), "game/doom_1993".to_owned());
    let links = store_links("Doom", Some(1993), &doom);
    assert_eq!(links.len(), 2);
    assert!(links.iter().all(|l| l.kind == "original" && l.title == "Doom"));
    assert!(store_badges(&BTreeMap::new()).is_empty());
}
