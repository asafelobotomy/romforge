//! Keeping the library small: how ROM names are packed, and giving free
//! pages back to the disk.

use rusqlite::Connection;

/// A ROM's name, read back from `roms.packed_name`: a name that is its
/// game's name and more (`Game (USA).sfc`) is kept as `char(1)` and the
/// rest (`.sfc`), which no DAT name can start with (migration 55); `r` and
/// `g` are the query's names for `roms` and `games`.
macro_rules! rom_name {
    ($r:literal, $g:literal) => {
        concat!(
            "(CASE WHEN substr(",
            $r,
            ".packed_name, 1, 1) = char(1) THEN ",
            $g,
            ".name || substr(",
            $r,
            ".packed_name, 2) ELSE ",
            $r,
            ".packed_name END)"
        )
    };
}
pub(crate) use rom_name;

/// How `roms.packed_name` keeps `rom` of a game named `game`.
pub(crate) fn pack_rom_name(game: &str, rom: &str) -> String {
    match rom.strip_prefix(game) {
        Some(rest) if !game.is_empty() => format!("\u{1}{rest}"),
        _ => rom.to_owned(),
    }
}

/// Free pages make up more than this part of the database (and at least
/// [`RECLAIM_MIN_PAGES`]): it is vacuumed.
const RECLAIM_SHARE: i64 = 4;
const RECLAIM_MIN_PAGES: i64 = 1024;

/// Vacuum the database when removed DATs (or anything else) left much of
/// it as free pages. Busy (another connection is reading, a statement is
/// running): left for next time. Whether it vacuumed.
pub(crate) fn reclaim_space(conn: &Connection) -> bool {
    let pages = |p: &str| conn.query_row(&format!("PRAGMA {p}"), [], |r| r.get::<_, i64>(0));
    let (Ok(free), Ok(total)) = (pages("freelist_count"), pages("page_count")) else {
        return false;
    };
    if free < RECLAIM_MIN_PAGES || free * RECLAIM_SHARE < total {
        return false;
    }
    conn.execute_batch("VACUUM").is_ok()
}
