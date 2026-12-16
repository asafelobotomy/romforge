//! One `settings` row by its key ([`super::key`]): the SQL every reader
//! and writer of the table shares. Each takes a `Connection`, so a
//! `Transaction` (which derefs to one) works too.

use rusqlite::{Connection, OptionalExtension, params};

/// The value kept under `key`, if any.
pub(crate) fn get(conn: &Connection, key: &str) -> rusqlite::Result<Option<String>> {
    conn.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0))
        .optional()
}

/// Keep `value` under `key`, over what was there.
pub(crate) fn set(conn: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

/// Forget `key`.
pub(crate) fn remove(conn: &Connection, key: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM settings WHERE key = ?1", [key])?;
    Ok(())
}

/// [`set`] `value`, or [`remove`] `key` for none.
pub(crate) fn put(conn: &Connection, key: &str, value: Option<&str>) -> rusqlite::Result<()> {
    match value {
        Some(v) => set(conn, key, v),
        None => remove(conn, key),
    }
}

/// Forget every key starting with `prefix` (taken as it is: `%` and `_`
/// are not wildcards). Returns how many went.
pub(crate) fn remove_prefixed(conn: &Connection, prefix: &str) -> rusqlite::Result<usize> {
    conn.execute(
        "DELETE FROM settings WHERE substr(key, 1, length(?1)) = ?1",
        [prefix],
    )
}

/// How many keys start with `prefix` (taken as it is).
pub(crate) fn count_prefixed(conn: &Connection, prefix: &str) -> rusqlite::Result<u64> {
    conn.query_row(
        "SELECT count(*) FROM settings WHERE substr(key, 1, length(?1)) = ?1",
        [prefix],
        |r| r.get(0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_set_put_remove() {
        let c = Connection::open_in_memory().unwrap();
        c.execute("CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT)", [])
            .unwrap();
        assert_eq!(get(&c, "a").unwrap(), None);
        set(&c, "a", "1").unwrap();
        set(&c, "a", "2").unwrap();
        assert_eq!(get(&c, "a").unwrap().as_deref(), Some("2"));
        put(&c, "a", None).unwrap();
        assert_eq!(get(&c, "a").unwrap(), None);
        put(&c, "x_1", Some("v")).unwrap();
        put(&c, "xy1", Some("v")).unwrap();
        assert_eq!(count_prefixed(&c, "x_").unwrap(), 1, "_ is no wildcard");
        assert_eq!(remove_prefixed(&c, "x").unwrap(), 2);
        remove(&c, "gone").unwrap();
    }
}
