//! Everything known about one row.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{Connection, OptionalExtension, params};

use super::links::{links, patch_links, shown_value};
use super::{Credit, Derived, GameDetail, LibraryView, Relation, RowFile, RowStatus, SeriesEntry, library};
use crate::{Error, systems};

/// Who made a game (or, for a translation or hack, its base game).
fn credits(conn: &Connection, system_id: i64, titles: &[&str]) -> Result<Vec<Credit>, Error> {
    let mut stmt = conn.prepare_cached(
        "SELECT c.field, c.label, c.qid, p.path, p.kind, p.url FROM credits c
         LEFT JOIN wikidata_pictures p ON p.qid = c.qid
         WHERE c.system_id = ?1 AND c.title = ?2",
    )?;
    for title in titles {
        let mut out: Vec<Credit> = stmt
            .query_map(params![system_id, title], |r| {
                let url: Option<String> = r.get(5)?;
                let role: String = r.get(0)?;
                let kind: Option<String> = r.get(4)?;
                // A studio shows its logo or nothing: a company's main
                // picture on Wikidata (P18) is its headquarters or a
                // product, never the studio itself.
                let studio = matches!(role.as_str(), "developer" | "publisher");
                if studio && kind.as_deref() != Some("logo") {
                    return Ok(Credit {
                        role,
                        name: r.get(1)?,
                        qid: r.get(2)?,
                        picture: None,
                        kind: None,
                        source: None,
                    });
                }
                Ok(Credit {
                    role,
                    name: r.get(1)?,
                    qid: r.get(2)?,
                    picture: r
                        .get::<_, Option<String>>(3)?
                        .filter(|p| std::path::Path::new(p).exists()),
                    kind,
                    source: url.and_then(|u| {
                        let file = u.rsplit_once("Special:FilePath/")?.1;
                        Some(format!("https://commons.wikimedia.org/wiki/File:{file}"))
                    }),
                })
            })?
            .collect::<Result<_, _>>()?;
        if !out.is_empty() {
            let order = |r: &str| crate::wikidata::CREDIT_FIELDS.iter().position(|f| *f == r);
            out.sort_by(|a, b| (order(&a.role), &a.name).cmp(&(order(&b.role), &b.name)));
            return Ok(out);
        }
    }
    Ok(Vec::new())
}

/// Everything known about one row of [`library`].
pub fn detail(conn: &Connection, id: &str) -> Result<GameDetail, Error> {
    detail_in(conn, &library(conn)?, id)
}

/// [`detail`] with the library already built (it costs a pass over every
/// file: build it once for many rows).
pub fn detail_in(conn: &Connection, view: &LibraryView, id: &str) -> Result<GameDetail, Error> {
    let row = view
        .rows
        .iter()
        .find(|r| r.id == id)
        .cloned()
        .ok_or_else(|| Error::Dat(format!("no library row {id:?}")))?;
    let mut fields = BTreeMap::new();
    let mut art = BTreeMap::new();
    let mut art_sources = BTreeMap::new();
    let mut field_sources = BTreeMap::new();
    let mut dats = Vec::new();
    // A derivative: what its files were named as.
    let mut proof = None;
    let derived: Option<Derived> = if row.status == RowStatus::Derivative {
        let mut stmt = conn.prepare(
            "SELECT m.base, m.relation, m.tag, m.proof FROM manual_ids m
             JOIN files f ON f.sha1 = m.sha1 AND f.size = m.size
             WHERE f.file_id = ?1 AND m.base IS NOT NULL",
        )?;
        let mut found = None;
        for id in &row.file_ids {
            let named = stmt
                .query_row([id], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, Option<String>>(2)?,
                        r.get::<_, Option<String>>(3)?,
                    ))
                })
                .optional()?;
            if let Some((base, rel, tag, by)) = named
                && let Some(relation) = Relation::parse(&rel)
            {
                proof = by;
                found = Some(Derived { relation, base, tag });
                break;
            }
        }
        found
    } else {
        None
    };
    if let Some(system_id) = row.system_id {
        // Its own metadata and art first; a derivative's gaps from its base.
        let titles: Vec<&str> = std::iter::once(row.title.as_str())
            .chain(derived.as_ref().map(|d| d.base.as_str()))
            .collect();
        for title in titles {
            for r in conn
                .prepare("SELECT field, value, source FROM game_meta WHERE system_id = ?1 AND title = ?2")?
                .query_map(params![system_id, title], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, Option<String>>(2)?,
                    ))
                })?
            {
                let (k, v, src) = r?;
                if fields.contains_key(&k) {
                    continue;
                }
                if let Some(v) = shown_value(&v) {
                    if let Some(src) = src {
                        field_sources.insert(k.clone(), src);
                    }
                    fields.insert(k, v);
                }
            }
            for r in conn
                .prepare(
                    "SELECT kind, path, coalesce(source, 'libretro') FROM art
                     WHERE system_id = ?1 AND title = ?2 AND path IS NOT NULL",
                )?
                .query_map(params![system_id, title], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                })?
            {
                let (k, p, src) = r?;
                if art.contains_key(&k) {
                    continue;
                }
                art_sources.insert(k.clone(), src);
                art.insert(k, p);
            }
        }
        dats = conn
            .prepare("SELECT DISTINCT d.name FROM games g JOIN dats d ON d.dat_id = g.dat_id WHERE g.name = ?1 AND d.system_id = ?2 ORDER BY d.name")?
            .query_map(params![row.title, system_id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
    }
    let mut stmt = conn.prepare(
        "SELECT path, member, status, size, sha1, header_kind, id_kind, id_serial, id_title, id_region, id_size,
                id_crc
             FROM files WHERE file_id = ?1",
    )?;
    let mut files = Vec::new();
    let mut cia = false;
    for id in &row.file_ids {
        let (f, loose_cia) = stmt.query_row([id], |r| {
            let path: String = r.get(0)?;
            let member: String = r.get(1)?;
            let loose_cia = member.is_empty() && crate::launch::is_cia(std::path::Path::new(&path));
            Ok((
                RowFile {
                    path: crate::report::display_path(&path, &member),
                    status: r.get(2)?,
                    size: r.get(3)?,
                    sha1: r.get(4)?,
                    header_kind: r.get(5)?,
                    game_id: crate::ident::GameId::from_columns(
                        r.get(6)?,
                        r.get(7)?,
                        r.get(8)?,
                        r.get(9)?,
                        r.get(10)?,
                        r.get(11)?,
                    ),
                },
                loose_cia,
            ))
        })?;
        cia |= loose_cia;
        files.push(f);
    }
    let links = if row.system_id.is_some() && row.status != RowStatus::Unknown {
        links(&row.title, row.system_name.as_deref(), &fields)
    } else {
        Vec::new()
    };
    let stores = super::store_links(&row.name.title, row.year, &fields);
    let mut series = Vec::new();
    // Wikidata's series, in order; else games of the same franchise that
    // romforge has metadata for.
    if let Some(series_qids) = fields.get("series_qid") {
        let mine: BTreeSet<String> = conn
            .prepare("SELECT qid FROM wikidata_match WHERE qid IS NOT NULL")?
            .query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        let me = fields.get("wikidata");
        let mut stmt =
            conn.prepare("SELECT qid, title, ordinal, year FROM series_members WHERE series_qid = ?1")?;
        let mut seen = BTreeSet::new();
        for s in series_qids.split(", ") {
            for r in stmt.query_map([s], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<i64>>(3)?,
                ))
            })? {
                let (qid, title, ordinal, year) = r?;
                if !seen.insert(qid.clone()) {
                    continue;
                }
                series.push(SeriesEntry {
                    current: me == Some(&qid),
                    in_library: mine.contains(&qid),
                    system: String::new(),
                    title,
                    year: year.map(|y| y.to_string()),
                    ordinal,
                });
            }
        }
        let num = |o: &Option<String>| o.as_deref().and_then(|v| v.parse::<f64>().ok());
        series.sort_by(|a, b| match (num(&a.ordinal), num(&b.ordinal)) {
            (Some(x), Some(y)) => x.total_cmp(&y),
            _ => (a.year.is_none(), &a.year, &a.title).cmp(&(b.year.is_none(), &b.year, &b.title)),
        });
    } else if let Some(franchise) = fields.get("franchise") {
        let mut stmt = conn.prepare(
            "SELECT f.system_id, f.title,
                    (SELECT value FROM game_meta y WHERE y.system_id = f.system_id
                       AND y.title = f.title AND y.field = 'releaseyear')
             FROM game_meta f WHERE f.field = 'franchise' AND f.value = ?1",
        )?;
        for r in stmt.query_map([franchise], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
            ))
        })? {
            let (system_id, title, year) = r?;
            series.push(SeriesEntry {
                current: Some(system_id) == row.system_id && title == row.title,
                in_library: true,
                system: systems::by_id(system_id).map_or(String::new(), |s| s.key.to_owned()),
                title,
                year,
                ordinal: None,
            });
        }
        series.sort_by(|a, b| {
            (a.year.is_none(), &a.year, &a.title).cmp(&(b.year.is_none(), &b.year, &b.title))
        });
    }
    let mut patched = None;
    for f in &files {
        if let Some(p) = crate::patcher::made_by(conn, &f.sha1, f.size)? {
            patched = Some(p);
            break;
        }
    }
    let (patch_links, patches) = match row.status {
        RowStatus::Verified | RowStatus::ByYou | RowStatus::Missing => (
            patch_links(&row.title),
            crate::patcher::paired_with(conn, row.system_id, &row.title)?,
        ),
        // A patch row: that patch.
        RowStatus::Patch => (
            Vec::new(),
            crate::patcher::patch_at(conn, row.id.strip_prefix("p:").unwrap_or(&row.id))?
                .into_iter()
                .collect(),
        ),
        _ => (Vec::new(), Vec::new()),
    };
    let credits = match row.system_id {
        Some(sid) => {
            let titles: Vec<&str> = std::iter::once(row.title.as_str())
                .chain(derived.as_ref().map(|d| d.base.as_str()))
                .collect();
            credits(conn, sid, &titles)?
        }
        None => Vec::new(),
    };
    // Named by Auto-identify: the facts it rests on.
    let auto = if matches!(row.status, RowStatus::ByYou | RowStatus::Derivative) {
        let mut stmt = conn.prepare_cached(
            "SELECT m.auto FROM manual_ids m JOIN files f ON f.sha1 = m.sha1 AND f.size = m.size
             WHERE f.file_id = ?1 AND m.auto IS NOT NULL",
        )?;
        let mut found = None;
        for id in &row.file_ids {
            found = stmt.query_row([id], |r| r.get::<_, String>(0)).optional()?;
            if found.is_some() {
                break;
            }
        }
        found
    } else {
        None
    };
    let play = match &row.system {
        Some(system) => crate::launch::play_stats(conn, system, &row.title)?,
        None => None,
    };
    Ok(GameDetail {
        cia: cia && row.playable,
        play,
        patched,
        patch_links,
        patches,
        proof,
        auto,
        credits,
        name: crate::names::parse(&row.title),
        derived,
        row,
        fields,
        art,
        art_sources,
        field_sources,
        files,
        gone: 0,
        away: false,
        dats,
        links,
        series,
        stores,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_studio_shows_its_logo_never_a_photo() {
        let conn = crate::db::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO credits (system_id, title, field, qid, label) VALUES
               (1, 'G', 'developer', 'Q1', 'Hq Studio'),
               (1, 'G', 'publisher', 'Q2', 'Logo Co'),
               (1, 'G', 'composer', 'Q3', 'A Person');
             INSERT INTO wikidata_pictures (qid, url, kind, path, checked_at) VALUES
               ('Q1', 'u1', 'photo', 'Cargo.toml', ''),
               ('Q2', 'u2', 'logo', 'Cargo.toml', ''),
               ('Q3', 'u3', 'photo', 'Cargo.toml', '');",
        )
        .unwrap();
        let cs = super::credits(&conn, 1, &["G"]).unwrap();
        let pic = |q: &str| cs.iter().find(|c| c.qid == q).unwrap().picture.is_some();
        assert!(!pic("Q1"), "a building is not a studio's picture");
        assert!(pic("Q2"));
        assert!(pic("Q3"), "people keep their photo");
    }
}
