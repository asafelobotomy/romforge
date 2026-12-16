//! Steam and GOG badges: whether a game, or a remake, remaster or edition
//! of it, can be bought on PC ([`crate::wikidata::stores`]).

use std::collections::{BTreeMap, HashMap};

use rusqlite::Connection;
use serde::Serialize;

use super::GameRow;
use crate::Error;
use crate::fetch;
use crate::wikidata::{PC_RELEASES, PcRelease};

/// The stores, in the order badges are shown.
pub const STORES: [&str; 2] = ["steam", "gog"];

/// A store a game is on, and as what.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct StoreBadge {
    /// "steam" or "gog".
    pub store: String,
    /// "original" (the game itself, ported), "remake", "remaster",
    /// "edition", "version"; each once, in that order.
    pub kinds: Vec<String>,
}

/// One store page of a game or of a remake, remaster or edition of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StoreLink {
    pub store: String,
    /// "original", "remake", "remaster", "edition" or "version".
    pub kind: String,
    pub title: String,
    pub year: Option<i32>,
    pub url: String,
}

const KINDS: [&str; 5] = ["original", "remake", "remaster", "edition", "version"];

/// A store page by its Wikidata ID: Steam's app number, GOG's
/// `game/<slug>` (an older value is the bare slug).
pub fn store_url(store: &str, id: &str) -> Option<String> {
    let id = id.trim();
    if id.is_empty() {
        return None;
    }
    match store {
        "steam" if id.chars().all(|c| c.is_ascii_digit()) => {
            Some(format!("https://store.steampowered.com/app/{id}/"))
        }
        "gog" => {
            let slug = id.strip_prefix("game/").unwrap_or(id);
            (!slug.contains('/'))
                .then(|| format!("https://www.gog.com/en/game/{}", fetch::encode_segment(slug)))
        }
        _ => None,
    }
}

fn ids<'a>(fields: &'a BTreeMap<String, String>, key: &str) -> impl Iterator<Item = &'a str> {
    fields
        .get(key)
        .into_iter()
        .flat_map(|v| v.split(", "))
        .map(str::trim)
        .filter(|v| !v.is_empty())
}

/// The game's own pages first, then its remakes', remasters' and
/// editions', oldest first; one per store and item. An ID the game shares
/// with one of them (Day of the Tentacle's item carries its Remastered's)
/// is that one's page, not the original's.
pub fn store_links(title: &str, year: Option<i32>, fields: &BTreeMap<String, String>) -> Vec<StoreLink> {
    let mut out = Vec::new();
    let related = releases(fields);
    for (store, key) in [("steam", "steam_appid"), ("gog", "gog_id")] {
        let theirs = |id: &str| {
            related.iter().any(|r| {
                if store == "steam" { &r.steam } else { &r.gog }
                    .iter()
                    .any(|x| x == id)
            })
        };
        if let Some(url) = ids(fields, key)
            .filter(|id| !theirs(id))
            .find_map(|id| store_url(store, id))
        {
            out.push(StoreLink {
                store: store.into(),
                kind: "original".into(),
                title: title.into(),
                year,
                url,
            });
        }
    }
    for r in related {
        for (store, list) in [("steam", &r.steam), ("gog", &r.gog)] {
            if let Some(url) = list.iter().find_map(|id| store_url(store, id)) {
                out.push(StoreLink {
                    store: store.into(),
                    kind: r.kind.clone(),
                    title: r.title.clone(),
                    year: r.year,
                    url,
                });
            }
        }
    }
    out
}

fn releases(fields: &BTreeMap<String, String>) -> Vec<PcRelease> {
    fields
        .get(PC_RELEASES)
        .and_then(|j| serde_json::from_str(j).ok())
        .unwrap_or_default()
}

/// The badges for a game's fields: one per store, with every kind found.
pub fn store_badges(fields: &BTreeMap<String, String>) -> Vec<StoreBadge> {
    let links = store_links("", None, fields);
    STORES
        .iter()
        .filter_map(|s| {
            let kinds: Vec<String> = KINDS
                .iter()
                .filter(|k| links.iter().any(|l| l.store == *s && l.kind == **k))
                .map(|k| (*k).to_owned())
                .collect();
            (!kinds.is_empty()).then(|| StoreBadge {
                store: (*s).to_owned(),
                kinds,
            })
        })
        .collect()
}

/// Each row's store badges: its own, else (a translation, hack or patch)
/// its game's.
pub(super) fn store_rows(conn: &Connection, rows: &mut [GameRow]) -> Result<(), Error> {
    let mut by: HashMap<(i64, String), BTreeMap<String, String>> = HashMap::new();
    for r in conn
        .prepare("SELECT system_id, title, field, value FROM game_meta WHERE field IN ('steam_appid', 'gog_id', ?1)")?
        .query_map([PC_RELEASES], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?
    {
        let (s, t, f, v) = r?;
        by.entry((s, t)).or_default().insert(f, v);
    }
    if by.is_empty() {
        return Ok(());
    }
    let badges: HashMap<(i64, String), Vec<StoreBadge>> =
        by.into_iter().map(|(k, f)| (k, store_badges(&f))).collect();
    let bases: HashMap<(i64, String), String> = conn
        .prepare("SELECT system_id, title, base FROM manual_ids WHERE base IS NOT NULL")?
        .query_map([], |r| Ok(((r.get(0)?, r.get(1)?), r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    for r in rows {
        let Some(sid) = r.system_id else { continue };
        let base = r
            .patch_of
            .as_ref()
            .map(|(t, _)| t.clone())
            .or_else(|| bases.get(&(sid, r.title.clone())).cloned());
        if let Some(b) = badges
            .get(&(sid, r.title.clone()))
            .or_else(|| base.and_then(|b| badges.get(&(sid, b))))
        {
            r.stores = b.clone();
        }
    }
    Ok(())
}
