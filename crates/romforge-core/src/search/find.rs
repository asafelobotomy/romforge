//! Searching a scraper (your DATs, or Wikidata) for a row.

use rusqlite::{Connection, OptionalExtension, params};

use super::{candidates_for, default_text};
use crate::{Error, systems, wikidata};
use crate::{titles, view};

/// Where a Search result comes from (the "Scraper" of the dialog).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scraper {
    /// Game names in your DATs (offline).
    Dat,
    /// Wikidata items, by label (free, no account).
    Wikidata,
}

impl std::str::FromStr for Scraper {
    type Err = crate::Error;

    /// `dat` or `wikidata`, as a shell names it.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "dat" => Ok(Scraper::Dat),
            "wikidata" => Ok(Scraper::Wikidata),
            other => Err(crate::Error::Settings(format!(
                "unknown scraper {other:?} (dat or wikidata)"
            ))),
        }
    }
}

/// Wikidata's entity search API (not the SPARQL query service).
pub const WIKIDATA_API: &str = "https://www.wikidata.org/w/api.php";

/// As the platform searched: the ones the file's header or extension
/// points at (every one, for Wikidata), whatever the row is listed under.
pub const ANY_THAT_FITS: &str = "";
/// As the platform searched: every one, whatever the file looks like.
pub const EVERY_PLATFORM: &str = "*";

/// How many results a search gives, at most: for what the owner typed (a
/// word like "mario" names many), and for a file's own name.
const TYPED_LIMIT: usize = 100;
const LIMIT: usize = 30;

/// One row of the results table.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Found {
    pub scraper: Scraper,
    /// DAT: the game name; Wikidata: the item id (Q…).
    pub id: String,
    pub title: String,
    /// System key.
    pub system: Option<String>,
    pub year: Option<i32>,
    /// 0..1: how much of the searched words the title shares.
    pub score: f32,
    /// Wikidata's one-line description ("1991 video game").
    pub description: Option<String>,
    /// DAT results: how strong a suggestion this is (never a match).
    #[serde(default)]
    pub band: Option<crate::suggest::Band>,
    /// DAT results: what agrees and what doesn't.
    #[serde(default)]
    pub evidence: Vec<crate::suggest::Evidence>,
    /// DAT results: taken as a translation or hack of this game (its name
    /// says so).
    #[serde(default)]
    pub derived: Option<view::Derived>,
}

/// Search one scraper for a row of `v` (the library's list). `text`: what
/// the owner typed (the row's title or file name when empty); `system`:
/// limit to this platform key, [`ANY_THAT_FITS`] or [`EVERY_PLATFORM`]
/// (`None`: the row's own platform, else what fits the file).
#[allow(clippy::too_many_arguments)]
pub fn find(
    conn: &Connection,
    v: &view::LibraryView,
    row_id: &str,
    scraper: Scraper,
    text: Option<&str>,
    system: Option<&str>,
    api: &str,
    databases: Option<&std::path::Path>,
) -> Result<Vec<Found>, Error> {
    let d = view::detail_in(conn, v, row_id)?;
    let text = text.map(str::trim).filter(|t| !t.is_empty());
    match scraper {
        Scraper::Dat => {
            let limit = if text.is_some() { TYPED_LIMIT } else { LIMIT };
            let mut year = conn.prepare_cached(
                "SELECT value FROM game_meta m JOIN systems s ON s.system_id = m.system_id
                 WHERE s.key = ?1 AND m.title = ?2 AND m.field = 'releaseyear'",
            )?;
            crate::suggest::for_detail(conn, databases, &d, text, system, limit)?
                .into_iter()
                .map(|t| {
                    let y: Option<String> = year
                        .query_row(params![t.system, t.title], |r| r.get(0))
                        .optional()?;
                    Ok(Found {
                        scraper,
                        id: t.title.clone(),
                        title: t.title,
                        system: Some(t.system),
                        year: y.and_then(|y| y.parse().ok()),
                        score: t.score,
                        description: Some(match &t.derived {
                            Some(d) => format!("{} · {}", t.band.label(), d.label()),
                            None => t.band.label().to_owned(),
                        }),
                        band: Some(t.band),
                        evidence: t.evidence,
                        derived: t.derived,
                    })
                })
                .collect()
        }
        Scraper::Wikidata => {
            let text = text.map_or_else(|| strip_tags(&default_text(&d.row)), str::to_owned);
            let system = match system {
                Some(ANY_THAT_FITS | EVERY_PLATFORM) => None,
                Some(key) => Some(key.to_owned()),
                None => d.row.system.clone(),
            };
            // Only video games, on that platform when it is known (same
            // P400 + P31 filter Enrich uses).
            let platforms = system
                .as_deref()
                .and_then(systems::by_key)
                .map(|s| s.wikidata)
                .filter(|p| !p.is_empty());
            let mut out = match platforms {
                Some(p) => search_games(api, &text, p, system.as_deref())?,
                None => {
                    let games = search_games(api, &text, &[], system.as_deref())?;
                    let url = format!(
                        "{api}?action=wbsearchentities&format=json&language=en&uselang=en&type=item&limit=20&search={}",
                        crate::fetch::encode_segment(&text)
                    );
                    // By how labels start too ("golden" for GoldenEye),
                    // which finds films and books as well: those go.
                    let mut by_label =
                        parse_entity_search(&crate::fetch::get_small(&url)?, &text, system.as_deref())?;
                    by_label.retain(|f| {
                        f.description.as_deref().is_none_or(|d| d.contains("game"))
                            && !games.iter().any(|g| g.id == f.id)
                    });
                    games.into_iter().chain(by_label).collect()
                }
            };
            // The candidates Enrich found equally good come too.
            for c in candidates_for(conn, &d)? {
                if !out.iter().any(|f| f.id == c.qid) {
                    out.push(Found {
                        scraper,
                        score: titles::score_typed(&text, &c.label),
                        year: c.years.first().copied(),
                        id: c.qid,
                        title: c.label,
                        system: system.clone(),
                        description: Some("candidate found by Enrich".into()),
                        band: None,
                        evidence: Vec::new(),
                        derived: None,
                    });
                }
            }
            // By how well the label fits; among equals, video games first.
            out.sort_by(|a, b| {
                let other = |f: &Found| !f.description.as_deref().is_some_and(|d| d.contains("game"));
                b.score.total_cmp(&a.score).then(other(a).cmp(&other(b)))
            });
            Ok(out)
        }
    }
}

/// MediaWiki search + entity labels: video games, on `platforms` only
/// (any, when empty).
fn search_games(
    api: &str,
    text: &str,
    platforms: &[&str],
    system: Option<&str>,
) -> Result<Vec<Found>, Error> {
    let on: Vec<String> = if platforms.is_empty() {
        vec![String::new()]
    } else {
        platforms
            .iter()
            .map(|p| format!(" haswbstatement:P400={p}"))
            .collect()
    };
    let mut ids: Vec<String> = Vec::new();
    for on in on {
        let sr = format!(
            "{text}{on} haswbstatement:P31={}|P31={}",
            wikidata::GAME,
            wikidata::EDITION
        );
        let url = format!(
            "{api}?action=query&list=search&format=json&srlimit=20&srsearch={}",
            crate::fetch::encode_segment(&sr)
        );
        for id in parse_page_ids(&crate::fetch::get_small(&url)?)? {
            if !ids.iter().any(|x| x == &id) {
                ids.push(id);
            }
        }
    }
    // As many as one request for labels takes.
    ids.truncate(50);
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let url = format!(
        "{api}?action=wbgetentities&format=json&props=labels|descriptions&languages=en|mul&ids={}",
        ids.join("|")
    );
    parse_entities(&crate::fetch::get_small(&url)?, text, system, &ids)
}

/// A DAT name as Wikidata would label it: [`view::search_title`] (no tags,
/// "Legend of Zelda, The" as "The Legend of Zelda"), and No-Intro's " - "
/// back to the colon it stands for.
pub(super) fn strip_tags(title: &str) -> String {
    view::search_title(title).replacen(" - ", ": ", 1)
}

/// The answer of `wbsearchentities`.
pub fn parse_entity_search(body: &[u8], text: &str, system: Option<&str>) -> Result<Vec<Found>, Error> {
    let v: serde_json::Value =
        serde_json::from_slice(body).map_err(|e| Error::Http(format!("Wikidata search answer: {e}")))?;
    let hits = v["search"]
        .as_array()
        .ok_or_else(|| Error::Http("Wikidata search answer has no results".into()))?;
    Ok(hits
        .iter()
        .filter_map(|h| {
            let id = h["id"].as_str()?.to_owned();
            let title = h["label"]
                .as_str()
                .or(h["display"]["label"]["value"].as_str())?
                .to_owned();
            let description = h["description"].as_str().map(str::to_owned);
            Some(found(id, title, description, text, system))
        })
        .collect())
}

/// Item ids from MediaWiki `list=search` (`title` is the Q id).
pub(super) fn parse_page_ids(body: &[u8]) -> Result<Vec<String>, Error> {
    let v: serde_json::Value =
        serde_json::from_slice(body).map_err(|e| Error::Http(format!("Wikidata search answer: {e}")))?;
    let hits = v["query"]["search"]
        .as_array()
        .ok_or_else(|| Error::Http("Wikidata search answer has no results".into()))?;
    Ok(hits
        .iter()
        .filter_map(|h| {
            let id = h["title"].as_str()?;
            wikidata::is_qid(id).then(|| id.to_owned())
        })
        .collect())
}

/// Labels and descriptions from `wbgetentities`, in `order`.
pub(super) fn parse_entities(
    body: &[u8],
    text: &str,
    system: Option<&str>,
    order: &[String],
) -> Result<Vec<Found>, Error> {
    let v: serde_json::Value =
        serde_json::from_slice(body).map_err(|e| Error::Http(format!("Wikidata entities answer: {e}")))?;
    let ents = v["entities"]
        .as_object()
        .ok_or_else(|| Error::Http("Wikidata entities answer has no entities".into()))?;
    Ok(order
        .iter()
        .filter_map(|id| {
            let e = ents.get(id)?;
            let title = lang_value(e, "labels")?;
            let description = lang_value(e, "descriptions");
            Some(found(id.clone(), title, description, text, system))
        })
        .collect())
}

fn lang_value(entity: &serde_json::Value, field: &str) -> Option<String> {
    let map = entity.get(field)?;
    map["en"]["value"]
        .as_str()
        .or_else(|| map["mul"]["value"].as_str())
        .map(str::to_owned)
}

fn found(id: String, title: String, description: Option<String>, text: &str, system: Option<&str>) -> Found {
    let year = description.as_deref().and_then(first_year);
    Found {
        scraper: Scraper::Wikidata,
        score: titles::score_typed(text, &title),
        id,
        title,
        system: system.map(str::to_owned),
        year,
        description,
        band: None,
        evidence: Vec::new(),
        derived: None,
    }
}

/// The first plausible release year in a text ("1991 video game").
pub(super) fn first_year(s: &str) -> Option<i32> {
    s.as_bytes()
        .windows(4)
        .enumerate()
        .filter(|(i, w)| {
            w.iter().all(u8::is_ascii_digit)
                && !s.as_bytes().get(i + 4).is_some_and(u8::is_ascii_digit)
                && (*i == 0 || !s.as_bytes()[i - 1].is_ascii_digit())
        })
        .filter_map(|(_, w)| std::str::from_utf8(w).ok()?.parse().ok())
        .find(|y| (1970..=2100).contains(y))
}
