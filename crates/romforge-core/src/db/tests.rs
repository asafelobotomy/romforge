use super::*;

/// A library from before migrations 54 and 55 keeps its ROMs' hashes (now
/// bytes), their names (packed) and every match on them.
#[test]
fn hashes_become_bytes_and_matches_stay() {
    let conn = Connection::open_in_memory().unwrap();
    conn.pragma_update(None, "foreign_keys", true).unwrap();
    conn.execute_batch(SCHEMA).unwrap();
    // Migration n is MIGRATIONS[n - 2]: every one before 54.
    for sql in &MIGRATIONS[..54 - 2] {
        conn.execute_batch(sql).unwrap();
    }
    conn.pragma_update(None, "user_version", 53).unwrap();
    conn.execute_batch(
        "INSERT INTO dats (name, source_path, source_sha256, imported_at) VALUES ('d', 's', 'x', 'now');
         INSERT INTO games (dat_id, name) VALUES (1, 'G');
         INSERT INTO roms (game_id, name, size, crc32, md5, sha1)
           VALUES (1, 'G.x', 4, '0a0b0c0d', NULL, '00112233445566778899aabbccddeeff00112233');
         INSERT INTO roms (game_id, name, size, crc32) VALUES (1, 'Other.bin', 4, '01020304');
         INSERT INTO scan_roots (path, scanned_at) VALUES ('/r', 'now');
         INSERT INTO files (root_id, path, size, crc32, md5, sha1, scanned_at)
           VALUES (1, '/r/G.x', 4, '0a0b0c0d', 'm', '00112233445566778899aabbccddeeff00112233', 'now');
         INSERT INTO matches (file_id, rom_id, via, stripped, out_of_scope) VALUES (1, 1, 'sha1', 0, 0);",
    )
    .unwrap();
    let conn = init(conn).unwrap();
    let (crc, md5, sha1): (Option<String>, Option<String>, Option<String>) = conn
        .query_row(
            "SELECT nullif(lower(hex(crc32_bin)), ''), nullif(lower(hex(md5_bin)), ''),
                    nullif(lower(hex(sha1_bin)), '')
             FROM roms WHERE sha1_bin = unhex('00112233445566778899AABBCCDDEEFF00112233')",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(crc.as_deref(), Some("0a0b0c0d"));
    assert_eq!(md5, None);
    assert_eq!(sha1.as_deref(), Some("00112233445566778899aabbccddeeff00112233"));
    let names: Vec<(String, String)> = conn
        .prepare(concat!(
            "SELECT r.packed_name, ",
            rom_name!("r", "g"),
            " FROM roms r JOIN games g ON g.game_id = r.game_id ORDER BY r.rom_id"
        ))
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        names,
        [
            ("\u{1}.x".to_owned(), "G.x".to_owned()),
            ("Other.bin".to_owned(), "Other.bin".to_owned())
        ]
    );
    assert_eq!(pack_rom_name("G", "G.x"), "\u{1}.x");
    assert_eq!(pack_rom_name("", "G.x"), "G.x");
    let matches: i64 = conn
        .query_row("SELECT count(*) FROM matches", [], |r| r.get(0))
        .unwrap();
    assert_eq!(matches, 1);
}
