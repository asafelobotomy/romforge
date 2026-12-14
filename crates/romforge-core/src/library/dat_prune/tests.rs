use super::*;

fn dat(name: &str, games: usize) -> String {
    let games: String = (0..games)
        .map(|i| {
            format!(r#"<game name="G{i}"><rom name="G{i}.x" size="4" crc="{i:08x}" sha1="{i:040x}"/></game>"#)
        })
        .collect();
    format!(r#"<datafile><header><name>{name}</name></header>{games}</datafile>"#)
}

fn count(lib: &Library, sql: &str) -> i64 {
    lib.conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

#[test]
fn dats_of_systems_without_files_are_listed_and_removed() {
    let mut lib = Library::open_in_memory().unwrap();
    lib.import_dat_bytes(dat("Nintendo - Game Boy", 3).as_bytes(), "gb.dat", None)
        .unwrap();
    lib.import_dat_bytes(
        dat("Nintendo - Super Nintendo Entertainment System", 2).as_bytes(),
        "snes.dat",
        None,
    )
    .unwrap();
    // A scanned SNES file: SNES is yours, Game Boy isn't.
    lib.conn
        .execute(
            "INSERT INTO scan_roots (path, scanned_at) VALUES ('/r', 'now')",
            [],
        )
        .unwrap();
    lib.conn
        .execute(
            "INSERT INTO files (root_id, path, size, crc32, md5, sha1, scanned_at)
             VALUES (1, '/r/a.sfc', 1, 'x', 'x', 'x', 'now')",
            [],
        )
        .unwrap();
    let unused = lib.unused_dat_systems().unwrap();
    assert_eq!(
        unused,
        [UnusedDats {
            key: "Game Boy",
            name: "Nintendo Game Boy",
            dats: 1,
            roms: 3
        }]
    );
    assert_eq!(lib.remove_dats_of(&["Game Boy"]).unwrap(), 1);
    assert_eq!(count(&lib, "SELECT count(*) FROM dats"), 1);
    assert_eq!(count(&lib, "SELECT count(*) FROM roms"), 2);
    assert!(lib.unused_dat_systems().unwrap().is_empty());
    assert!(lib.remove_dats_of(&["nope"]).is_err());
}

#[test]
fn much_free_space_is_given_back() {
    let mut lib = Library::open_in_memory().unwrap();
    lib.import_dat_bytes(dat("Nintendo - Game Boy", 60_000).as_bytes(), "gb.dat", None)
        .unwrap();
    let pages = |lib: &Library| count(lib, "PRAGMA page_count");
    let before = pages(&lib);
    lib.remove_dats_of(&["Game Boy"]).unwrap();
    assert!(pages(&lib) < before / 2, "{} of {before} pages left", pages(&lib));
    assert_eq!(count(&lib, "PRAGMA freelist_count"), 0);
}
