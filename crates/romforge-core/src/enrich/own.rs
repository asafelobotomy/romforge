//! A game's facts set by hand. One is kept in `game_meta` as any other,
//! from the source [`USER`], which ranks before every other
//! ([`super::rank`]): Enrich fills and refreshes the rest and never
//! replaces it. Clearing it lets Enrich fill the fact again.

use rusqlite::{Connection, OptionalExtension, params};

use crate::Error;

/// The source of a fact set by hand.
pub const USER: &str = "user";

/// The facts that can be set by hand: the `game_meta` field and its name.
pub const EDITABLE: &[(&str, &str)] = &[
    ("releaseyear", "Released (year)"),
    ("genre", "Genre"),
    ("users", "Players"),
    ("developer", "Developer"),
    ("publisher", "Publisher"),
    ("franchise", "Series"),
    ("description", "Overview"),
];

/// Set `field` of a game to `value` by hand, or with none (or nothing
/// but spaces) take the hand-set value away. Returns whether anything
/// changed.
pub fn set_fact(
    conn: &Connection,
    system: &str,
    title: &str,
    field: &str,
    value: Option<&str>,
) -> Result<bool, Error> {
    if !EDITABLE.iter().any(|(f, _)| *f == field) {
        let known: Vec<&str> = EDITABLE.iter().map(|(f, _)| *f).collect();
        return Err(Error::Settings(format!(
            "{field:?} can't be set by hand: {}",
            known.join(", ")
        )));
    }
    let id: i64 = conn
        .query_row("SELECT system_id FROM systems WHERE key = ?1", [system], |r| {
            r.get(0)
        })
        .optional()?
        .ok_or_else(|| Error::UnknownSystem(system.to_owned()))?;
    let Some(value) = value.map(str::trim).filter(|v| !v.is_empty()) else {
        let n = conn.execute(
            "DELETE FROM game_meta WHERE system_id = ?1 AND title = ?2 AND field = ?3 AND source = ?4",
            params![id, title, field, USER],
        )?;
        return Ok(n > 0);
    };
    if field == "releaseyear" && !(value.len() == 4 && value.bytes().all(|b| b.is_ascii_digit())) {
        return Err(Error::Settings("a year is four digits, like 1994".into()));
    }
    let wrote = super::put_field(conn, id, title, field, value, USER, false)?;
    if wrote && field == "releaseyear" {
        // The month and day stored were another year's.
        conn.execute(
            "DELETE FROM game_meta WHERE system_id = ?1 AND title = ?2
               AND field IN ('releasemonth', 'releaseday', 'releases') AND source IS NOT ?3",
            params![id, title, USER],
        )?;
    }
    Ok(wrote)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enrich::{LIBRETRO, put_field};

    #[test]
    fn a_fact_set_by_hand_outlasts_enrich_until_cleared() {
        let lib = crate::Library::open_in_memory().unwrap();
        let conn = &lib.conn;
        let key = crate::systems::SYSTEMS[0].key;
        let id = crate::systems::SYSTEMS[0].id;
        let get = |f: &str| -> Option<(String, String)> {
            conn.query_row(
                "SELECT value, source FROM game_meta WHERE system_id = ?1 AND title = 'G' AND field = ?2",
                params![id, f],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .unwrap()
        };
        put_field(conn, id, "G", "genre", "Action", LIBRETRO, false).unwrap();
        put_field(conn, id, "G", "releaseyear", "1994", LIBRETRO, false).unwrap();
        put_field(conn, id, "G", "releasemonth", "3", LIBRETRO, false).unwrap();
        assert!(set_fact(conn, key, "G", "genre", Some(" Role-playing ")).unwrap());
        assert_eq!(get("genre"), Some(("Role-playing".into(), USER.into())));
        // Enrich's best source doesn't replace it.
        assert!(!put_field(conn, id, "G", "genre", "Action", LIBRETRO, false).unwrap());
        assert_eq!(get("genre").unwrap().0, "Role-playing");
        // A year by hand drops the other date's month.
        assert!(set_fact(conn, key, "G", "releaseyear", Some("1995")).unwrap());
        assert_eq!(get("releasemonth"), None);
        assert!(set_fact(conn, key, "G", "releaseyear", Some("95")).is_err());
        assert!(set_fact(conn, key, "G", "serial", Some("X")).is_err());
        assert!(set_fact(conn, "nope", "G", "genre", Some("X")).is_err());
        // Cleared, Enrich fills it again.
        assert!(set_fact(conn, key, "G", "genre", Some("  ")).unwrap());
        assert_eq!(get("genre"), None);
        assert!(!set_fact(conn, key, "G", "genre", None).unwrap());
        assert!(put_field(conn, id, "G", "genre", "Action", LIBRETRO, false).unwrap());
        assert_eq!(get("genre"), Some(("Action".into(), LIBRETRO.into())));
    }
}
