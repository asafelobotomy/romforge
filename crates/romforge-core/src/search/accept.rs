//! Taking the suggestions of several rows at once (the app's "Name as
//! suggested"): each row's strongest suggestion, when it is a name match or
//! better (a "possible" one is never taken unasked), named as the owner
//! would in Search: identified by you, or a translation or hack of the DAT
//! game when the file's name says so. Never verified (house rule 8).
//!
//! Auto-identify ([`auto`]) takes only the suggestions that are sure
//! ([`crate::suggest::sure`]): several facts agree, one read from the file
//! itself, none contradicts and no other game fits as well. It keeps the
//! facts with the name, and a name it gave that you Forget isn't given
//! again.

use std::collections::HashMap;
use std::path::Path;

use rusqlite::Connection;

use super::{Need, name, queue};
use crate::{Error, view};

/// What became of one row.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Accepted {
    pub row_id: String,
    /// The row's title (its file name, for an unknown file).
    pub file: String,
    /// What it is named now.
    pub named: Option<String>,
    /// Why it wasn't.
    pub why_not: Option<String>,
}

/// Name each of `ids` by its strongest suggestion. `databases`: the
/// downloaded databases' folder (LaunchBox's names help the suggestions).
/// `progress(done, total)` follows each row; asked to stop, the rows not
/// reached stay as they are (and aren't listed).
pub fn accept(
    conn: &mut Connection,
    v: &view::LibraryView,
    ids: &[String],
    databases: Option<&Path>,
    cancel: &crate::job::Cancel,
    progress: impl FnMut(usize, usize),
) -> Result<Vec<Accepted>, Error> {
    take(conn, v, Some(ids), databases, cancel, progress, false)
}

/// Auto-identify: name each of `ids` (every row no hash identified, when
/// `None`) by its suggestion when it is sure; the others are left, each
/// saying why. Files whose name from romforge you Forgot are left too.
pub fn auto(
    conn: &mut Connection,
    v: &view::LibraryView,
    ids: Option<&[String]>,
    databases: Option<&Path>,
    cancel: &crate::job::Cancel,
    progress: impl FnMut(usize, usize),
) -> Result<Vec<Accepted>, Error> {
    take(conn, v, ids, databases, cancel, progress, true)
}

fn take(
    conn: &mut Connection,
    v: &view::LibraryView,
    ids: Option<&[String]>,
    databases: Option<&Path>,
    cancel: &crate::job::Cancel,
    mut progress: impl FnMut(usize, usize),
    sure_only: bool,
) -> Result<Vec<Accepted>, Error> {
    let items = queue(conn, v, ids, databases)?;
    let all: Vec<String>;
    let ids = match ids {
        Some(ids) => ids,
        None => {
            all = items
                .iter()
                .filter(|q| q.need == Need::Identify)
                .map(|q| q.row_id.clone())
                .collect();
            &all
        }
    };
    let to_name: HashMap<&str, _> = items
        .iter()
        .filter(|q| q.need == Need::Identify)
        .map(|q| (q.row_id.as_str(), q))
        .collect();
    let titles: HashMap<&str, &str> = v.rows.iter().map(|r| (r.id.as_str(), r.title.as_str())).collect();
    // All the names in one transaction, and the library's statuses worked
    // out once at the end (not once per row).
    let tx = conn.transaction()?;
    let mut out = Vec::new();
    for (n, id) in ids.iter().enumerate() {
        progress(n, ids.len());
        if cancel.is_set() {
            break;
        }
        let item = to_name.get(id.as_str());
        let mut done = Accepted {
            row_id: id.clone(),
            file: titles.get(id.as_str()).map(|t| t.to_string()).unwrap_or_default(),
            named: None,
            why_not: None,
        };
        let doubt = item.and_then(|q| q.doubt.as_ref()).filter(|_| sure_only);
        let auto = item.and_then(|q| q.sure.as_deref()).filter(|_| sure_only);
        let declined = if sure_only {
            let d = view::detail_in(&tx, v, id)?;
            declined(&tx, &d)?
        } else {
            false
        };
        match item.and_then(|q| q.suggestion.as_ref()) {
            _ if declined => done.why_not = Some("you forgot the name romforge gave it".into()),
            Some(_) if doubt.is_some() => done.why_not = doubt.cloned(),
            Some(s) if s.band.acceptable() => {
                let title = s
                    .derived
                    .as_ref()
                    .map_or_else(|| s.title.clone(), view::Derived::title);
                let d = view::detail_in(&tx, v, id)?;
                // A row that can't be named this way says why; the others
                // are still named.
                match name(&tx, &d, &s.system, &title, s.derived.as_ref(), auto) {
                    Ok(()) => done.named = Some(title),
                    Err(Error::Search(why)) => done.why_not = Some(why),
                    Err(e) => return Err(e),
                }
            }
            Some(s) => done.why_not = Some(format!("only possibly {}: pick it in Search", s.title)),
            None if item.is_some() => done.why_not = Some("no suggestion: name it in Search".into()),
            None => done.why_not = Some("already identified".into()),
        }
        out.push(done);
    }
    crate::identify::identify(&tx, crate::identify::Relook::Nothing)?;
    tx.commit()?;
    Ok(out)
}

/// Whether you forgot a name romforge gave one of the row's files.
fn declined(conn: &Connection, d: &view::GameDetail) -> Result<bool, Error> {
    let mut stmt = conn.prepare_cached("SELECT 1 FROM proofs_declined WHERE sha1 = ?1 AND size = ?2")?;
    for f in &d.files {
        if stmt.exists(rusqlite::params![f.sha1, f.size])? {
            return Ok(true);
        }
    }
    Ok(false)
}
