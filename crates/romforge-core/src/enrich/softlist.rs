//! MAME's software lists (`hash/<list>.xml`, CC0-1.0; metadata sources
//! step 3, 2026-12-17): publisher, release date, serial and the native
//! title of cartridge games, matched by SHA1 (house rule 8).
//!
//! Only a software with one ROM can be a whole file of yours, so only those
//! are kept. The lists are fetched like libretro's metadata files (kept in
//! the cache folder's `metadat/`, asked whether they changed) and indexed
//! in `<cache>/softlists.sqlite`, rebuilt for a list when its text
//! changes. The index can be deleted at any time.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use quick_xml::XmlVersion;
use quick_xml::events::{BytesStart, Event};
use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest as _, Sha256};

use super::*;

/// The source name values from the lists are stored under.
pub const SOURCE: &str = "mame";
const INDEX: &str = "softlists.sqlite";

/// One software with a single ROM.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    pub sha1: String,
    pub size: u64,
    pub publisher: Option<String>,
    pub year: Option<String>,
    /// `YYYYMMDD`, parts unknown as `xx`.
    pub release: Option<String>,
    pub serial: Option<String>,
    pub alt_title: Option<String>,
}

fn attr(e: &BytesStart, name: &str) -> Option<String> {
    e.attributes()
        .flatten()
        .find(|a| a.key.local_name().as_ref() == name)
        .and_then(|a| {
            a.normalized_value(XmlVersion::Implicit1_0)
                .ok()
                .map(|v| v.trim().to_owned())
        })
}

fn parse_size(s: &str) -> Option<u64> {
    match s.strip_prefix("0x") {
        Some(hex) => u64::from_str_radix(hex, 16).ok(),
        None => s.parse().ok(),
    }
}

/// The single-ROM entries of a software list.
pub(crate) fn parse(xml: &[u8]) -> Result<Vec<Entry>, Error> {
    let mut reader = quick_xml::Reader::from_reader(xml);
    let mut out = Vec::new();
    let mut cur: Option<(Entry, Vec<(String, u64)>)> = None;
    let mut stack: Vec<String> = Vec::new();
    let mut text = String::new();
    let mut buf = Vec::new();
    loop {
        let event = reader
            .read_event_into(&mut buf)
            .map_err(|e| Error::Dat(e.to_string()))?;
        match &event {
            Event::Start(e) | Event::Empty(e) => {
                let tag = e.local_name().as_ref().to_owned();
                text.clear();
                match tag.as_str() {
                    "software" => cur = Some((Entry::default(), Vec::new())),
                    "info" => {
                        if let (Some((entry, _)), Some(name), Some(v)) =
                            (cur.as_mut(), attr(e, "name"), attr(e, "value"))
                        {
                            match name.as_str() {
                                "serial" => entry.serial = v.split(',').next().map(|s| s.trim().to_owned()),
                                "release" => entry.release = Some(v),
                                "alt_title" => entry.alt_title = Some(v),
                                _ => {}
                            }
                        }
                    }
                    "rom" if stack.last().is_some_and(|t| t == "dataarea") => {
                        if let (Some((_, roms)), Some(sha1), Some(size)) = (
                            cur.as_mut(),
                            attr(e, "sha1"),
                            attr(e, "size").and_then(|s| parse_size(&s)),
                        ) && attr(e, "name").is_some()
                        {
                            roms.push((sha1.to_ascii_lowercase(), size));
                        }
                    }
                    _ => {}
                }
                if matches!(event, Event::Start(_)) {
                    stack.push(tag);
                }
            }
            Event::Text(t) => text.push_str(&t.xml_content(XmlVersion::Implicit1_0)),
            Event::GeneralRef(r) => {
                if let Some(s) = quick_xml::escape::resolve_predefined_entity(r) {
                    text.push_str(s);
                }
            }
            Event::End(_) => {
                let tag = stack.pop().unwrap_or_default();
                let value = std::mem::take(&mut text).trim().to_owned();
                match tag.as_str() {
                    "year" | "publisher" if !value.is_empty() => {
                        if let Some((entry, _)) = cur.as_mut() {
                            if tag == "year" {
                                entry.year = Some(value);
                            } else {
                                entry.publisher = Some(value);
                            }
                        }
                    }
                    "software" => {
                        if let Some((mut entry, roms)) = cur.take()
                            && let [(sha1, size)] = roms.as_slice()
                        {
                            entry.sha1 = sha1.clone();
                            entry.size = *size;
                            out.push(entry);
                        }
                    }
                    _ => {}
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    Ok(out)
}

/// The fields an entry gives a game.
pub(crate) fn fields(e: &Entry, title: &str) -> Vec<(&'static str, String)> {
    let mut out: Vec<(&'static str, String)> = Vec::new();
    if let Some(p) = e.publisher.as_deref().filter(|p| !p.contains('<')) {
        out.push(("publisher", p.to_owned()));
    }
    // `20031117`, `2003xxxx`, else the year (`199?` is no year).
    let date = e
        .release
        .as_deref()
        .filter(|r| r.len() == 8)
        .map(|r| {
            let (y, m, d) = (&r[..4], &r[4..6], &r[6..]);
            [y, m, d]
                .iter()
                .take_while(|p| p.bytes().all(|b| b.is_ascii_digit()))
                .copied()
                .collect::<Vec<_>>()
                .join("-")
        })
        .filter(|d| d.len() >= 4)
        .or_else(|| {
            e.year
                .clone()
                .filter(|y| y.len() == 4 && y.bytes().all(|b| b.is_ascii_digit()))
        });
    if let Some(d) = date {
        out.extend(
            fields::release_fields([(d.as_str(), "")])
                .into_iter()
                .filter(|(f, _)| *f != "releases"),
        );
    }
    if let Some(s) = &e.serial {
        out.push(("serial", s.clone()));
    }
    // As Wikidata's: only a title in another script.
    if let Some(a) = e.alt_title.as_deref().filter(|a| !a.is_ascii() && *a != title) {
        out.push(("original_title", a.to_owned()));
    }
    out
}

fn open_index(cache: &Path) -> Result<Connection, Error> {
    std::fs::create_dir_all(cache)?;
    let conn = Connection::open(cache.join(INDEX))?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS lists (name TEXT PRIMARY KEY, sha256 TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS entries (
             list TEXT NOT NULL, sha1 TEXT NOT NULL, size INTEGER NOT NULL,
             publisher TEXT, year TEXT, release TEXT, serial TEXT, alt_title TEXT);
         CREATE INDEX IF NOT EXISTS entries_sha1 ON entries(sha1);",
    )?;
    Ok(conn)
}

/// Fetch `list` (unless unchanged) and index it again if its text changed.
fn refresh(
    index: &mut Connection,
    cache: &Path,
    base: &str,
    list: &str,
    halted: &mut HashSet<String>,
) -> Result<(), Error> {
    let url = format!("{base}/{}.xml", fetch::percent_encode(list));
    let Some(body) = metacache::get_kept(cache, &url, halted)? else {
        return Ok(());
    };
    let sha = crate::hash::hex(&Sha256::digest(&body));
    let had: Option<String> = index
        .query_row("SELECT sha256 FROM lists WHERE name = ?1", [list], |r| r.get(0))
        .optional()?;
    if had.as_deref() == Some(sha.as_str()) {
        return Ok(());
    }
    let entries = parse(&body)?;
    let tx = index.transaction()?;
    tx.execute("DELETE FROM entries WHERE list = ?1", [list])?;
    {
        let mut ins = tx.prepare(
            "INSERT INTO entries (list, sha1, size, publisher, year, release, serial, alt_title)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        )?;
        for e in &entries {
            ins.execute(params![
                list,
                e.sha1,
                e.size as i64,
                e.publisher,
                e.year,
                e.release,
                e.serial,
                e.alt_title
            ])?;
        }
    }
    tx.execute(
        "INSERT OR REPLACE INTO lists (name, sha256) VALUES (?1, ?2)",
        params![list, sha],
    )?;
    tx.commit()?;
    Ok(())
}

/// The one entry of `lists` that is the game's one ROM.
fn lookup(index: &Connection, lists: &[&str], roms: &[(String, u64)]) -> Result<Option<Entry>, Error> {
    let [(sha1, size)] = roms else {
        return Ok(None);
    };
    let mut stmt = index.prepare_cached(
        "SELECT list, publisher, year, release, serial, alt_title FROM entries WHERE sha1 = ?1 AND size = ?2",
    )?;
    let found: Vec<Entry> = stmt
        .query_map(params![sha1.to_ascii_lowercase(), *size as i64], |r| {
            Ok((
                r.get::<_, String>(0)?,
                Entry {
                    sha1: sha1.clone(),
                    size: *size,
                    publisher: r.get(1)?,
                    year: r.get(2)?,
                    release: r.get(3)?,
                    serial: r.get(4)?,
                    alt_title: r.get(5)?,
                },
            ))
        })?
        .filter_map(Result::ok)
        .filter(|(l, _)| lists.contains(&l.as_str()))
        .map(|(_, e)| e)
        .collect();
    // The same ROM in two entries (a re-release): only when they agree.
    Ok(match found.as_slice() {
        [one] => Some(one.clone()),
        [first, rest @ ..] if rest.iter().all(|e| e == first) => Some(first.clone()),
        _ => None,
    })
}

/// Fill the games you have from their systems' software lists; how many
/// got a field. Errors go to `errors`.
pub(super) fn fill(
    conn: &Connection,
    cache: &Path,
    base: &str,
    have: &BTreeMap<(i64, String), Vec<String>>,
    roms_of: impl Fn(i64, &str) -> Result<Vec<(String, u64)>, Error>,
    halted: &mut HashSet<String>,
    errors: &mut Vec<String>,
) -> Result<usize, Error> {
    let systems: BTreeMap<i64, &'static [&'static str]> = have
        .keys()
        .filter_map(|(id, _)| systems::by_id(*id).map(|s| (*id, s.softlists)))
        .filter(|(_, l)| !l.is_empty())
        .collect();
    if systems.is_empty() {
        return Ok(0);
    }
    let mut index = open_index(cache)?;
    for lists in systems.values() {
        for list in *lists {
            if let Err(e) = refresh(&mut index, cache, base, list, halted) {
                errors.push(format!("MAME software list {list}: {e}"));
            }
        }
    }
    let mut filled = 0;
    for (system_id, game) in have.keys() {
        let Some(lists) = systems.get(system_id) else {
            continue;
        };
        let Some(entry) = lookup(&index, lists, &roms_of(*system_id, game)?)? else {
            continue;
        };
        let mine = fields(&entry, game);
        if !mine.is_empty() && fields::put_fields(conn, *system_id, game, &mine, SOURCE)? {
            filled += 1;
        }
    }
    Ok(filled)
}

#[cfg(test)]
mod tests;
