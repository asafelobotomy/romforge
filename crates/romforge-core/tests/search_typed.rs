//! Search with words the owner typed, and the platforms it looks on.

use romforge_core::search::{ANY_THAT_FITS, EVERY_PLATFORM, Found, Scraper};
use romforge_core::{Library, Scope};

mod common;
use common::serve::serve;

/// A SNES and a Game Boy DAT, and one unknown SNES file.
fn library(dir: &std::path::Path) -> (Library, String) {
    let dat = |system: &str, games: &[&str]| {
        let games: String = games
            .iter()
            .enumerate()
            .map(|(i, g)| {
                format!(r#"<game name="{g}"><rom name="{g}.rom" size="2048" crc="0000000{i}"/></game>"#)
            })
            .collect();
        format!("<datafile><header><name>{system}</name></header>{games}</datafile>")
    };
    let snes = [
        "Legend of Zelda, The - A Link to the Past (USA)",
        "Super Mario World (USA)",
    ];
    let gb = ["Legend of Zelda, The - Link's Awakening (USA)"];
    let mut lib = Library::open_in_memory().unwrap();
    for (name, body) in [
        (
            "snes.dat",
            dat("Nintendo - Super Nintendo Entertainment System", &snes),
        ),
        ("gb.dat", dat("Nintendo - Game Boy", &gb)),
    ] {
        std::fs::write(dir.join(name), body).unwrap();
        lib.import_dat(dir.join(name), None).unwrap();
    }
    let roms = dir.join("roms");
    std::fs::create_dir(&roms).unwrap();
    std::fs::write(roms.join("Mystery, The (USA) [h1].sfc"), vec![1u8; 4096]).unwrap();
    lib.scan(&roms, Scope::All).unwrap();
    let q = lib.search_queue(None).unwrap();
    assert_eq!(q[0].text, "The Mystery", "the words a person would type");
    (lib, q[0].row_id.clone())
}

fn titles(found: &[Found]) -> Vec<&str> {
    found.iter().map(|f| f.title.as_str()).collect()
}

#[test]
fn part_of_a_title_is_enough_and_every_platform_can_be_searched() {
    let tmp = tempfile::tempdir().unwrap();
    let (lib, row) = library(tmp.path());
    let find = |text: &str, system: Option<&str>| {
        lib.search_find(&row, Scraper::Dat, Some(text), system, "")
            .unwrap()
    };
    let link = "Legend of Zelda, The - A Link to the Past (USA)";
    // On what a .sfc can be for.
    assert_eq!(titles(&find("zelda", None)), [link]);
    assert_eq!(titles(&find(" zel ", Some(ANY_THAT_FITS))), [link]);
    let all = find("zelda", Some(EVERY_PLATFORM));
    assert_eq!(all.len(), 2, "{all:?}");
    assert_eq!(
        titles(&find("zelda", Some("Game Boy"))),
        ["Legend of Zelda, The - Link's Awakening (USA)"]
    );
    assert!(find("zelda 3", Some(EVERY_PLATFORM)).is_empty());
    // Part of a title is only ever a possible one.
    assert!(all.iter().all(|f| !f.band.unwrap().acceptable()));
}

#[test]
fn wikidata_without_a_platform_gives_games_only() {
    let tmp = tempfile::tempdir().unwrap();
    let (lib, row) = library(tmp.path());
    let (api, log) = serve(|path| {
        let json = if path.contains("wbsearchentities") {
            r#"{"search":[{"id":"Q2","label":"Mystery","description":"1998 film"},
                {"id":"Q1","label":"Mystery","description":"1990 video game"},
                {"id":"Q3","label":"Mystery House","description":"1980 adventure game"}]}"#
        } else if path.contains("wbgetentities") {
            r#"{"entities":{"Q1":{"labels":{"en":{"value":"Mystery"}},"descriptions":{"en":{"value":"1990 video game"}}}}}"#
        } else {
            r#"{"query":{"search":[{"title":"Q1"}]}}"#
        };
        Some(json.as_bytes().to_vec())
    });
    let ids = |system: Option<&str>| {
        lib.search_find(&row, Scraper::Wikidata, None, system, &api)
            .unwrap()
            .into_iter()
            .map(|f| f.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(Some(ANY_THAT_FITS)), ["Q1", "Q3"], "no film, none twice");
    assert!(log.lock().unwrap().iter().all(|p| !p.contains("P400")));
    log.lock().unwrap().clear();
    assert_eq!(ids(Some("SNES")), ["Q1"]);
    assert!(log.lock().unwrap()[0].contains("P400"));
}
