//! Hasheous (hasheous.org; metadata sources step 6, 2026-12-17): a free
//! service, no key, that maps a ROM's hash to the game in its DATs and to
//! the game's pages elsewhere (IGDB, Wikipedia, ...). Asked by the SHA1 of
//! a game's first ROM, only for games a DAT verified (their hashes are the
//! DATs' own) and only while the game still lacks a publisher or a release
//! year once the open sources ran (libretro has those for most games, so
//! few are asked; the host gets one request a second). One request per game:
//! an array body means "all of these", not "each of these". Its
//! publisher, release date, description (never its AI-written one) and
//! Wikipedia article fill what is empty, in IGDB's place. Answers,
//! including "not found", are kept in `<cache>/hasheous.sqlite` and asked
//! again after [`ASK_AGAIN`].

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, params};

use super::*;

pub const BASE: &str = "https://hasheous.org";
/// The source values from it are stored under.
pub const SOURCE: &str = "hasheous";
const INDEX: &str = "hasheous.sqlite";
/// How long an answer is kept (seconds).
const ASK_AGAIN: i64 = 30 * 24 * 3600;
/// The fields that, all present, make asking pointless.
const WANTED: [&str; 2] = ["publisher", "releaseyear"];

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// The fields one answer (`HashLookup`, JSON) gives.
pub(crate) fn fields(body: &[u8]) -> Vec<(&'static str, String)> {
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(body) else {
        return Vec::new();
    };
    let text = |v: &serde_json::Value| {
        v.as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    let mut out: Vec<(&'static str, String)> = Vec::new();
    out.extend(text(&v["publisher"]["name"]).map(|p| ("publisher", p)));
    let attrs = v["attributes"].as_array().cloned().unwrap_or_default();
    let attr = |name: &str| {
        attrs
            .iter()
            .find(|a| a["attributeName"] == name)
            .and_then(|a| text(&a["value"]))
    };
    out.extend(attr("Description").map(|d| ("description", d)));
    // TOSEC-style: `1985-09-13`, `1985`, `19xx`.
    if let Some(year) = text(&v["signature"]["game"]["year"]) {
        out.extend(
            fields::release_fields([(year.as_str(), "")])
                .into_iter()
                .filter(|(f, _)| *f != "releases"),
        );
    }
    let wiki = v["metadata"].as_array().and_then(|m| {
        m.iter()
            .find(|i| i["source"] == "Wikipedia" && i["status"] == "Mapped")
            .and_then(|i| text(&i["id"]).or_else(|| text(&i["link"])))
    });
    out.extend(
        wiki.as_deref()
            .and_then(crate::extdb::wikipedia_title)
            .map(|t| ("wikipedia", t)),
    );
    out
}

fn open(cache: &std::path::Path) -> Result<Connection, Error> {
    std::fs::create_dir_all(cache)?;
    let conn = Connection::open(cache.join(INDEX))?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS answers (sha1 TEXT PRIMARY KEY, body BLOB, checked_at INTEGER NOT NULL)",
    )?;
    Ok(conn)
}

/// Whether the game still lacks one of [`WANTED`].
fn lacks(conn: &Connection, system_id: i64, game: &str) -> Result<bool, Error> {
    let n: i64 = conn.query_row(
        "SELECT count(DISTINCT field) FROM game_meta WHERE system_id = ?1 AND title = ?2
           AND field IN ('publisher', 'releaseyear') AND trim(value) <> ''",
        params![system_id, game],
        |r| r.get(0),
    )?;
    Ok((n as usize) < WANTED.len())
}

/// The SHA1 of the game's first ROM in its DATs, when a DAT verified it.
fn first_sha1(conn: &Connection, system_id: i64, game: &str) -> Result<Option<String>, Error> {
    Ok(conn
        .prepare_cached(concat!(
            "SELECT lower(hex(r.sha1_bin)) FROM roms r JOIN games g ON g.game_id = r.game_id
             JOIN dats d ON d.dat_id = g.dat_id
             JOIN matches m ON m.rom_id = r.rom_id AND m.via IN ",
            crate::report::strong!(),
            " WHERE d.system_id = ?1 AND g.name = ?2 AND r.sha1_bin IS NOT NULL ORDER BY r.rom_id LIMIT 1"
        ))?
        .query_row(params![system_id, game], |r| r.get(0))
        .optional()?)
}

/// Fill the games you have that still lack a field; how many got one.
/// The first failure that isn't "not found" stops the asking for this run
/// (and is the one error reported).
pub(super) fn fill(
    conn: &Connection,
    opts: &EnrichOptions,
    have: &BTreeMap<(i64, String), Vec<String>>,
    errors: &mut Vec<String>,
) -> Result<usize, Error> {
    let Some(base) = opts.hasheous.as_deref() else {
        return Ok(0);
    };
    let index = open(&opts.cache_dir)?;
    let mut filled = 0;
    for (system_id, game) in have.keys() {
        if opts.cancel.is_set() {
            break;
        }
        if !lacks(conn, *system_id, game)? {
            continue;
        }
        let Some(sha1) = first_sha1(conn, *system_id, game)? else {
            continue;
        };
        let kept: Option<(Option<Vec<u8>>, i64)> = index
            .query_row(
                "SELECT body, checked_at FROM answers WHERE sha1 = ?1",
                [&sha1],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let body = match kept {
            Some((body, at)) if !opts.refresh && now() - at < ASK_AGAIN => body,
            _ => {
                let url = format!("{base}/api/v1/Lookup/ByHash/sha1/{sha1}");
                // Its 404 is plain text: "not found in any signature database".
                let body = match fetch::get_optional(&url) {
                    Ok(b) => b,
                    Err(e) => {
                        errors.push(format!("Hasheous: {e}"));
                        break;
                    }
                };
                index.execute(
                    "INSERT OR REPLACE INTO answers (sha1, body, checked_at) VALUES (?1, ?2, ?3)",
                    params![sha1, body, now()],
                )?;
                body
            }
        };
        let Some(body) = body else { continue };
        let mine = fields(&body);
        if !mine.is_empty() && fields::put_fields(conn, *system_id, game, &mine, SOURCE)? {
            filled += 1;
        }
    }
    Ok(filled)
}

#[cfg(test)]
mod tests;
