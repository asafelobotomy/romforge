use super::*;

/// DuckStation's gamedb.yaml: indexed by serial key.
pub(super) fn build_duckstation(yaml: &Path, out: &Path) -> Result<i64, Error> {
    // The real file is about 3 MB.
    let mut text = String::new();
    std::fs::File::open(yaml)?
        .take(256 << 20)
        .read_to_string(&mut text)?;
    let entries = crate::serialdb::parse_duckstation(&text);
    if entries.is_empty() {
        return Err(Error::Http(
            "not DuckStation's gamedb.yaml: no games in it".into(),
        ));
    }
    let mut conn = crate::serialdb::create(out)?;
    crate::serialdb::store(&mut conn, &entries)?;
    Ok(entries.len() as i64)
}

/// DuckStation's entry for a game by its serial keys
/// ([`crate::serialdb::game_keys`]).
pub fn duckstation_lookup(conn: &Connection, keys: &[String]) -> Result<Option<Found>, Error> {
    Ok(crate::serialdb::lookup(conn, keys)?.map(|e| Found {
        fields: e.fields(),
        images: Vec::new(),
    }))
}
