use super::*;

const US: &str = r#"{
  "70010000000025": {"id": "01007EF00011E000", "name": "The Legend of Zelda\u2122: Breath of the Wild",
    "publisher": "Nintendo", "releaseDate": 20170303, "description": "Step into a world.",
    "category": ["Adventure", "Action"], "numberOfPlayers": 1, "isDemo": false,
    "iconUrl": "https://img.example/icon.jpg", "bannerUrl": "https://img.example/banner.jpg",
    "screenshots": ["https://img.example/s1.jpg", "file:///etc/passwd"]},
  "70010000096817": {"id": "01007EF00011E000", "name": "Zelda \u2013 Nintendo Switch\u2122 2 Edition",
    "publisher": "Nintendo", "releaseDate": 20250605, "isDemo": false},
  "70010000000099": {"id": "01007EF00011E000", "name": "Zelda Demo", "releaseDate": 20160101, "isDemo": true},
  "70010000000100": {"id": "01007EF00011E001", "name": "Zelda DLC", "releaseDate": 20170303},
  "70010000000101": {"id": null, "name": "No ID"},
  "70010000000102": {"id": "0100000000010000", "name": "  Super   Mario Odyssey\u00ae ",
    "releaseDate": null, "category": null, "screenshots": null}
}"#;

const JP: &str = r#"{
  "1": {"id": "01007ef00011e000", "name": "ゼルダの伝説 ブレス オブ ザ ワイルド", "releaseDate": 20170303},
  "2": {"id": "0100F2C0115B6000", "name": "ペルソナ５ スクランブル", "releaseDate": 20200220}
}"#;

#[test]
fn applications_only_the_full_games_first_release() {
    let titles = parse(US.as_bytes()).unwrap();
    assert_eq!(titles.len(), 2);
    let zelda = titles.iter().find(|t| t.id == "01007EF00011E000").unwrap();
    assert_eq!(zelda.name, "The Legend of Zelda: Breath of the Wild");
    assert_eq!(zelda.release, Some(20170303));
    assert_eq!(zelda.players, Some(1));
    assert_eq!(zelda.genres, ["Adventure", "Action"]);
    // Only web addresses are pictures.
    assert_eq!(zelda.screenshots, ["https://img.example/s1.jpg"]);
    let mario = titles.iter().find(|t| t.id == "0100000000010000").unwrap();
    assert_eq!(mario.name, "Super Mario Odyssey");
    assert_eq!(mario.release, None);
    assert!(!is_application("01007EF00011E001"));
    assert!(!is_application("01007EF00011E800"));
}

#[test]
fn the_index_prefers_us_names_and_keeps_the_japanese_one() {
    let dir = tempfile::tempdir().unwrap();
    let mut index = open(dir.path()).unwrap();
    store(&mut index, "JP.ja", &parse(JP.as_bytes()).unwrap(), None).unwrap();
    store(
        &mut index,
        "US.en",
        &parse(US.as_bytes()).unwrap(),
        Some("etag:\"x\""),
    )
    .unwrap();
    let (zelda, original) = lookup(&index, "01007ef00011e000").unwrap().unwrap();
    assert_eq!(zelda.name, "The Legend of Zelda: Breath of the Wild");
    assert_eq!(zelda.publisher.as_deref(), Some("Nintendo"));
    assert_eq!(original.as_deref(), Some("ゼルダの伝説 ブレス オブ ザ ワイルド"));
    // Japan's eShop alone: its own name, nothing "original" besides.
    let (p5, original) = lookup(&index, "0100F2C0115B6000").unwrap().unwrap();
    assert_eq!(p5.name, "ペルソナ５ スクランブル");
    assert_eq!(original, None);
    assert_eq!(lookup(&index, "0100000000000001").unwrap(), None);
    let names = names(&index).unwrap();
    assert_eq!(names.len(), 3);
    assert!(names.contains(&(
        "01007EF00011E000".into(),
        "The Legend of Zelda: Breath of the Wild".into()
    )));
    // A file stored again replaces only its own rows.
    store(&mut index, "US.en", &[], None).unwrap();
    assert_eq!(
        lookup(&index, "01007EF00011E000").unwrap().unwrap().0.name,
        "ゼルダの伝説 ブレス オブ ザ ワイルド"
    );
}

#[test]
fn a_file_checked_today_is_not_asked_again() {
    let dir = tempfile::tempdir().unwrap();
    let mut index = open(dir.path()).unwrap();
    for f in FILES {
        store(&mut index, f, &[], None).unwrap();
    }
    drop(index);
    let mut errors = Vec::new();
    // Nothing listens there: asked, it would fail.
    refresh(dir.path(), "http://127.0.0.1:9", false, &mut errors).unwrap();
    assert!(errors.is_empty(), "{errors:?}");
    refresh(dir.path(), "http://127.0.0.1:9", true, &mut errors).unwrap();
    assert_eq!(errors.len(), FILES.len());
}
