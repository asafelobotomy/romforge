use super::*;

const HOME: &str = "* [Not this](Template)\n## Directory\n### Nintendo\n* [NES/Famicom](NES)\n\
    * [Misc. Pages](Misc.-Pages)\n* [Elsewhere](https://example.org/x)\n";
const TABLE: &str = "List of Guides\n\n|Game|Guide|RA Page|\n|:--|:--|:--|\n\
    |Final Fantasy VI|[Full](Final-Fantasy-VI-(SNES))|[341](https://retroachievements.org/game/341)\n\
    |Eien no Filena|[[m]](https://github.com/RetroAchievements/guides/wiki/Eien-no-Filena)|[2836](https://retroachievements.org/game/2836)|\n\
    |Oracles|[Full](Oracles-%E2%80%90-(GBC)#top)|[710](https://retroachievements.org/game/710) & [676](https://retroachievements.org/game/676)\n\
    |Broken|no link|[9](https://retroachievements.org/game/9)\n";

#[test]
fn the_wikis_lists() {
    assert_eq!(directory(HOME), ["NES", "Misc.-Pages"]);
    let mut i = Index::new();
    read_table(TABLE, &mut i);
    let g = |page: &str, label: &str| {
        vec![Guide {
            page: page.into(),
            label: label.into(),
        }]
    };
    assert_eq!(i[&341], g("Final-Fantasy-VI-(SNES)", "Full guide"));
    assert_eq!(i[&2836], g("Eien-no-Filena", "Missable achievements"));
    assert_eq!(i[&710], g("Oracles-‐-(GBC)", "Full guide"));
    assert_eq!(i[&676], i[&710], "one guide for two games");
    assert!(!i.contains_key(&9));
}

#[test]
fn only_wiki_pages_and_known_hosts() {
    assert_eq!(page_of("../../etc/passwd"), None);
    assert_eq!(page_of("%2e%2e%2fx"), None);
    assert_eq!(page_of("https://evil.org/RetroAchievements/guides/wiki/X"), None);
    assert!(page(Path::new("/nowhere"), "a/b", false).is_err());

    for ok in [
        "https://media.retroachievements.org/Badge/1.png",
        "https://github.com/user-attachments/assets/1-2",
        "https://i.imgur.com/a.png",
        "https://s3-eu-west-1.amazonaws.com/i.retroachievements.org/Badge/1.png",
    ] {
        assert!(allowed(ok), "{ok}");
    }
    for bad in [
        "http://i.imgur.com/a.png",
        "https://notimgur.com/a.png",
        "https://imgur.com@evil.org/a.png",
        "https://s3-eu-west-1.amazonaws.com/other/1.png",
        "https://127.0.0.1/a.png",
        "file:///etc/passwd",
    ] {
        assert!(!allowed(bad), "{bad}");
    }
    assert_eq!(
        picture(Path::new("/nowhere"), "https://evil.org/a.png").unwrap(),
        None
    );
    assert_eq!(picture_kind(b"<svg onload="), None);
    assert_eq!(picture_kind(b"RIFF1234WEBPVP8 "), Some("webp"));
}

#[test]
fn a_kept_page_opens_without_the_network() {
    let t = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir(t.path())).unwrap();
    std::fs::write(page_file(t.path(), "Doom"), "# Doom").unwrap();
    let p = page(t.path(), "Doom", false).unwrap();
    assert_eq!((p.text.as_str(), p.saved, p.offline), ("# Doom", false, false));
    assert_eq!(p.url, format!("{WIKI}Doom"));

    // Its pictures, one kept and one from a host not asked.
    let url = "https://i.imgur.com/a.png";
    std::fs::write(dir(t.path()).join(format!("{}.png", named(url))), "x").unwrap();
    let urls = [url.to_owned(), "https://evil.org/b.png".to_owned()];
    let s = save(t.path(), "Doom", &urls, false, &Cancel::default(), &mut |_| {}).unwrap();
    assert_eq!((s.pictures, s.missing), (1, 1));
    assert!(page(t.path(), "Doom", false).unwrap().saved);
}

#[test]
fn the_list_is_kept_a_week() {
    let conn = crate::db::open_in_memory().unwrap();
    assert!(index(&conn).unwrap().is_none());
    let mut i = Index::new();
    read_table(TABLE, &mut i);
    store::put(&conn, store::GUIDES, &i).unwrap();
    assert_eq!(index(&conn).unwrap().unwrap().0, i);
    assert!(
        !refresh(&conn, false, &Cancel::default()).unwrap(),
        "not asked again"
    );
}
