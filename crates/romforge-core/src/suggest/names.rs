//! The DAT names Search weighs a file against, and their title index,
//! kept between searches: building them reads every game of the DATs
//! asked for (all of them for a file on no known platform), which took
//! longer than the rest of a search.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use rusqlite::Connection;

use super::Names;
use super::facts::dat_names;
use crate::{Error, titles};

/// How many sets of systems are kept (each search names one).
const KEEP: usize = 8;

/// (database, systems, which DATs it has): DATs are only ever added or
/// removed whole, and one imported again gets a new `dat_id`, so the
/// count and the ids' sums change with any of their games.
type Key = (PathBuf, Vec<i64>, (i64, f64, f64));

static KEPT: Mutex<Vec<(Key, Arc<Names>)>> = Mutex::new(Vec::new());

/// The names and index for `systems` (every DAT's when empty), built
/// again only when the DATs changed. A database in memory keeps none.
pub(super) fn names_for(conn: &Connection, systems: &[i64]) -> Result<Arc<Names>, Error> {
    let build = || -> Result<Arc<Names>, Error> {
        let names = dat_names(conn, systems)?;
        let index = titles::TitleIndex::new(names.keys().cloned());
        Ok(Arc::new((names, index)))
    };
    let Some(path) = conn.path().filter(|p| !p.is_empty()).map(PathBuf::from) else {
        return build();
    };
    let dats = conn.query_row(
        "SELECT count(*), total(dat_id), total(system_id) FROM dats",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let key: Key = (path, systems.to_vec(), dats);
    let same = |k: &Key| k.0 == key.0 && k.1 == key.1 && k.2 == key.2;
    if let Some((_, n)) = KEPT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .find(|(k, _)| same(k))
    {
        return Ok(n.clone());
    }
    // Built outside the lock: another search waits on nothing meanwhile.
    let names = build()?;
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    // An older build for the same database and systems goes.
    kept.retain(|(k, _)| !(k.0 == key.0 && k.1 == key.1));
    if kept.len() >= KEEP {
        kept.remove(0);
    }
    kept.push((key, names.clone()));
    Ok(names)
}
