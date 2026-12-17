//! Switch games' eShop listings from blawar/titledb
//! ([`crate::nx::titledb`]): fields by the game's title ID, and the eShop's
//! icon, banner and first screenshot as art. The title ID is the one the
//! game's own files give (an NSP's ticket), else the one titledb names the
//! game by, when only one.

use std::collections::BTreeMap;

use rusqlite::{Connection, params};

use super::*;
use crate::nx::titledb::{self, SOURCE, Title};

/// Whether `system_id` is a system whose files give Switch title IDs.
fn is_switch(system_id: i64) -> bool {
    systems::by_id(system_id).is_some_and(|s| s.ident.contains(&"switch"))
}

/// The index, brought up to date, when any of the games is a Switch game.
pub(super) fn open_for(
    opts: &EnrichOptions,
    have: &BTreeMap<(i64, String), Vec<String>>,
    errors: &mut Vec<String>,
) -> Option<Connection> {
    if !have.keys().any(|(s, _)| is_switch(*s)) {
        return None;
    }
    match titledb::refresh(&opts.cache_dir, &opts.titledb_base, opts.refresh, errors) {
        Ok(index) => Some(index),
        Err(e) => {
            errors.push(format!("titledb: {e}"));
            None
        }
    }
}

/// The game's title ID: its files' (when they agree), else titledb's
/// one ID for its name.
pub(super) fn title_id(conn: &Connection, system_id: i64, title: &str) -> Result<Option<String>, Error> {
    let one = |ids: Vec<String>| -> Option<String> {
        let mut ids: Vec<String> = ids.into_iter().map(|i| i.to_ascii_uppercase()).collect();
        ids.sort();
        ids.dedup();
        match ids.as_slice() {
            [id] if titledb::is_application(id) => Some(id.clone()),
            _ => None,
        }
    };
    let own: Vec<String> = conn
        .prepare_cached(
            "SELECT DISTINCT f.id_serial FROM manual_ids m
             JOIN files f ON f.sha1 = m.sha1 AND f.size = m.size
             WHERE m.system_id = ?1 AND m.title = ?2 AND f.id_kind = 'switch' AND f.id_serial IS NOT NULL",
        )?
        .query_map(params![system_id, title], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    if !own.is_empty() {
        return Ok(one(own));
    }
    let named: Vec<String> = conn
        .prepare_cached(
            "SELECT DISTINCT key FROM serials WHERE system_id = ?1 AND title = ?2 AND source = ?3",
        )?
        .query_map(params![system_id, title, SOURCE], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(one(named))
}

/// The fields a listing gives a game.
pub(crate) fn fields(t: &Title, original: Option<&str>) -> Vec<(&'static str, String)> {
    let mut out: Vec<(&'static str, String)> = Vec::new();
    out.extend(t.description.clone().map(|d| ("description", d)));
    out.extend(t.publisher.clone().map(|p| ("publisher", p)));
    if !t.genres.is_empty() {
        out.push(("genre", t.genres.join(", ")));
    }
    out.extend(t.players.map(|n| ("users", n.to_string())));
    if let Some(d) = t.release {
        let date = format!("{:04}-{:02}-{:02}", d / 10000, d / 100 % 100, d % 100);
        out.extend(
            fields::release_fields([(date.as_str(), "")])
                .into_iter()
                .filter(|(f, _)| *f != "releases"),
        );
    }
    out.extend(original.map(|o| ("original_title", o.to_owned())));
    out
}

/// The eShop's pictures of a listing.
pub(crate) fn art(t: &Title) -> Vec<ArtFound> {
    [
        (ArtKind::Icon, t.icon.as_ref()),
        (ArtKind::Hero, t.banner.as_ref()),
        (ArtKind::Snap, t.screenshots.first()),
    ]
    .into_iter()
    .filter_map(|(kind, url)| url.map(|u| ArtFound::new(kind, u.clone())))
    .collect()
}

/// The listing of a game, if titledb has its title ID.
pub(super) fn listing(
    conn: &Connection,
    index: &Connection,
    system_id: i64,
    title: &str,
) -> Result<Option<(Title, Option<String>)>, Error> {
    if !is_switch(system_id) {
        return Ok(None);
    }
    match title_id(conn, system_id, title)? {
        Some(id) => titledb::lookup(index, &id),
        None => Ok(None),
    }
}

/// Fill the Switch games you have from their listings; how many got a
/// field.
pub(super) fn fill(
    conn: &Connection,
    index: &Connection,
    have: &BTreeMap<(i64, String), Vec<String>>,
) -> Result<usize, Error> {
    let mut filled = 0;
    for (system_id, game) in have.keys() {
        let Some((t, original)) = listing(conn, index, *system_id, game)? else {
            continue;
        };
        let mine = fields(&t, original.as_deref());
        if !mine.is_empty() && fields::put_fields(conn, *system_id, game, &mine, SOURCE)? {
            filled += 1;
        }
    }
    Ok(filled)
}
