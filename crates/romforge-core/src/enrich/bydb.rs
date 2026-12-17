//! Fields from the game databases: PCSX2's GameIndex for PlayStation 2
//! games (fetched like libretro's files), and last the databases the user
//! downloaded (OpenVGDB by hash, LaunchBox by title, DuckStation by
//! serial), which fill only what nothing else had (house rule 10).

use super::run::game_roms;
use super::*;
use crate::serialdb;

/// Whether `system_id`'s discs carry `kind`'s serials.
fn has_ident(system_id: i64, kind: &str) -> bool {
    systems::by_id(system_id).is_some_and(|s| s.ident.contains(&kind))
}

/// PCSX2's native titles and compatibility for the PlayStation 2 games you
/// have; how many got a field. A file that can't be had goes to `errors`.
pub(super) fn pcsx2_fill(
    conn: &Connection,
    opts: &EnrichOptions,
    have: &BTreeMap<(i64, String), Vec<String>>,
    errors: &mut Vec<String>,
) -> Result<usize, Error> {
    if !have.keys().any(|(s, _)| has_ident(*s, "ps2")) {
        return Ok(0);
    }
    let index = match serialdb::refresh_pcsx2(&opts.cache_dir, &opts.pcsx2_url, opts.refresh) {
        Ok(i) => i,
        Err(e) => {
            errors.push(format!("PCSX2 GameIndex: {e}"));
            return Ok(0);
        }
    };
    let mut filled = 0;
    for (system_id, game) in have.keys().filter(|(s, _)| has_ident(*s, "ps2")) {
        let keys = serialdb::game_keys(conn, *system_id, game)?;
        let Some(entry) = serialdb::lookup(&index, &keys)? else {
            continue;
        };
        if fields::put_fields(conn, *system_id, game, &entry.fields(), serialdb::PCSX2)? {
            filled += 1;
        }
    }
    Ok(filled)
}

/// Fields from the downloaded databases that nothing else had.
pub(super) fn extdb_fill(
    conn: &Connection,
    opts: &EnrichOptions,
    have: &BTreeMap<(i64, String), Vec<String>>,
    ovgdb: &Option<Connection>,
    lbdb: &Option<Connection>,
    report: &mut EnrichReport,
) -> Result<(), Error> {
    // Last, the downloaded databases fill fields nothing else had:
    // OpenVGDB by hash first, then LaunchBox by title, then DuckStation
    // by serial (PlayStation).
    let dsdb = opts
        .extdb
        .as_deref()
        .and_then(|d| crate::extdb::open(crate::extdb::ExtDb::DuckStation, d));
    if ovgdb.is_some() || lbdb.is_some() || dsdb.is_some() {
        for (system_id, game) in have.keys() {
            if opts.cancel.is_set() {
                break;
            }
            let Some(system) = systems::by_id(*system_id) else {
                continue;
            };
            let mut found: Vec<(&'static str, &'static str, String)> = Vec::new();
            if let Some(db) = &ovgdb {
                match crate::extdb::openvgdb_lookup(db, &game_roms(conn, *system_id, game)?) {
                    Ok(Some(f)) => found.extend(f.fields.into_iter().map(|(k, v)| ("openvgdb", k, v))),
                    Ok(None) => {}
                    Err(e) => report.errors.push(format!("OpenVGDB: {e}")),
                }
            }
            if let Some(db) = &lbdb {
                match crate::extdb::launchbox_lookup(db, system, game, &opts.launchbox_images) {
                    Ok(Some(f)) => found.extend(f.fields.into_iter().map(|(k, v)| ("launchbox", k, v))),
                    Ok(None) => {}
                    Err(e) => report.errors.push(format!("LaunchBox: {e}")),
                }
            }
            if let Some(db) = dsdb.as_ref().filter(|_| has_ident(*system_id, "ps1")) {
                let keys = serialdb::game_keys(conn, *system_id, game)?;
                match crate::extdb::duckstation_lookup(db, &keys) {
                    Ok(Some(f)) => found.extend(f.fields.into_iter().map(|(k, v)| ("duckstation", k, v))),
                    Ok(None) => {}
                    Err(e) => report.errors.push(format!("DuckStation: {e}")),
                }
            }
            let mut filled = false;
            for source in ["openvgdb", "launchbox", "duckstation"] {
                let mine: Vec<(&str, String)> = found
                    .iter()
                    .filter(|(s, _, _)| *s == source)
                    .map(|(_, f, v)| (*f, v.clone()))
                    .collect();
                // Nothing found: what it gave before stays.
                if mine.is_empty() {
                    continue;
                }
                filled |= put_fields(conn, *system_id, game, &mine, source)?;
            }
            if filled {
                report.extdb_games += 1;
            }
        }
    }
    Ok(())
}
