use super::*;

/// A library with two NES games (one headered, matched by its
/// headerless hash) and a PlayStation disc known only by Wikidata.
fn library() -> crate::Library {
    let lib = crate::Library::open_in_memory().unwrap();
    let c = &lib.conn;
    c.execute_batch(
        "INSERT INTO dats (dat_id, system_id, name, source_path, source_sha256, imported_at)
            VALUES (1, 1, 'NES', 'x', 'x', 'now'), (2, 14, 'PS', 'y', 'y', 'now');
         INSERT INTO games (game_id, dat_id, name) VALUES (1, 1, 'Mega Man (USA)'), (2, 1, 'Other (USA)'),
            (3, 2, 'Crash (USA)');
         INSERT INTO roms (rom_id, game_id, packed_name) VALUES (1, 1, 'a'), (2, 2, 'b'), (3, 3, 'c');
         INSERT INTO scan_roots (root_id, path, scanned_at) VALUES (1, '/r', 'now');
         INSERT INTO files (file_id, root_id, path, size, crc32, md5, sha1, stripped_md5, scanned_at, status)
            VALUES (1, 1, '/r/mm.nes', 1, 'x', 'AAAA', 'x', 'BBBB', 'now', 'matched'),
                   (2, 1, '/r/o.nes', 1, 'x', 'CCCC', 'x', NULL, 'now', 'matched');
         INSERT INTO matches (file_id, rom_id, via, stripped, out_of_scope) VALUES (1, 1, 'md5', 1, 0),
            (2, 2, 'md5', 0, 0);
         INSERT INTO game_meta (system_id, title, field, value) VALUES (14, 'Crash (USA)', 'retroachievements_id', '11');",
    )
    .unwrap();
    lib
}

#[test]
fn library_games_by_hash_and_by_wikidata() {
    let lib = library();
    let c = &lib.conn;
    assert_eq!(
        library_consoles(c).unwrap(),
        [7],
        "NES; the disc has no match row"
    );
    let sets = sets_from(&serde_json::json!([
        {"ID": 1448, "Title": "Mega Man", "NumAchievements": 40, "Points": 400, "NumLeaderboards": 2,
         "Hashes": ["bbbb"]},
        {"ID": 9, "Title": "Nope", "Hashes": ["dddd"]}
    ]));
    store::put(c, &store::hashes_key(7), &sets).unwrap();
    let got = linked(c).unwrap();
    assert_eq!(got.len(), 2, "{got:?}");
    let mm = got.iter().find(|l| l.title == "Mega Man (USA)").unwrap();
    assert_eq!(
        (mm.set.game_id, mm.via, mm.system.as_str()),
        (1448, Via::Hash, "NES")
    );
    assert_eq!(mm.row_id, "g:1:Mega Man (USA)");
    assert_eq!(mm.set.achievements, 40);
    let crash = got.iter().find(|l| l.system == "PlayStation").unwrap();
    assert_eq!((crash.set.game_id, crash.via), (11, Via::Wikidata));
}

#[test]
fn hashes_are_asked_for_once_a_week() {
    let lib = library();
    let c = &lib.conn;
    store::put(c, &store::hashes_key(7), &Vec::<Set>::new()).unwrap();
    // Kept this week: no request (a request would fail here: no key).
    assert_eq!(refresh_hashes(c, "", &[7], &Cancel::default()).unwrap(), 0);
}
