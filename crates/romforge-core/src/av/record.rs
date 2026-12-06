//! What the antivirus said about each file, kept in the library: a file
//! found clean (`av_checked`) is not looked at again until its size or
//! modification time changes; a flagged one (`av_threats`) keeps the
//! user's choice for it.
//!
//! A flagged file's state: `held` (kept out of the library until you
//! choose; Settings `scan_imports` = `block`), `warned` (let in, with a
//! warning; `warn`), `quarantined` (moved away, [`super::vault`]),
//! `allowed` (you let it in) or `deleted`.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, params};

use crate::Error;
use crate::job::Cancel;
use crate::scan::Stamp;

/// One file the antivirus flagged.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Threat {
    pub id: i64,
    pub path: PathBuf,
    /// The threat's name, as the antivirus gave it.
    pub threat: String,
    /// `oysterAV` or `ClamAV`.
    pub engine: String,
    pub found_at: String,
    /// `held`, `warned`, `quarantined`, `allowed` or `deleted`.
    pub state: String,
    /// Where Quarantine put it (`oysterav:<id>`, or a path).
    pub vault: Option<String>,
}

/// What the antivirus did for one scan or import.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct AvCheck {
    /// The antivirus used; `None`: neither oysterAV nor ClamAV is
    /// installed, so nothing was checked.
    pub engine: Option<String>,
    /// Settings' `scan_imports`: `block` or `warn`.
    pub mode: String,
    /// Files looked at now.
    pub checked: usize,
    /// Files that could not be (no antivirus, or it failed): they are let
    /// in and looked at again next time.
    pub unchecked: usize,
    /// Why the antivirus failed, when it did.
    pub error: Option<String>,
    /// Flagged files among these (found now or before), still `held` or
    /// `warned`.
    pub threats: Vec<Threat>,
}

impl AvCheck {
    /// Another folder's check added to this one.
    pub fn add(&mut self, other: AvCheck) {
        if self.engine.is_none() {
            self.engine = other.engine;
        }
        self.checked += other.checked;
        self.unchecked += other.unchecked;
        if self.error.is_none() {
            self.error = other.error;
        }
        for t in other.threats {
            if !self.threats.iter().any(|m| m.id == t.id) {
                self.threats.push(t);
            }
        }
    }

    /// The files to keep out: flagged and still held.
    pub fn held(&self) -> Vec<PathBuf> {
        self.threats
            .iter()
            .filter(|t| t.state == "held")
            .map(|t| t.path.clone())
            .collect()
    }
}

pub(crate) fn threat_row(r: &rusqlite::Row) -> rusqlite::Result<Threat> {
    Ok(Threat {
        id: r.get(0)?,
        path: PathBuf::from(r.get::<_, String>(1)?),
        threat: r.get(2)?,
        engine: r.get(3)?,
        found_at: r.get(4)?,
        state: r.get(5)?,
        vault: r.get(6)?,
    })
}

pub(crate) const THREAT_COLUMNS: &str = "threat_id, path, threat, engine, found_at, state, vault";

fn threat_at(conn: &Connection, path: &str) -> Result<Option<(Threat, Stamp)>, Error> {
    Ok(conn
        .query_row(
            &format!("SELECT {THREAT_COLUMNS}, disk_size, mtime FROM av_threats WHERE path = ?1"),
            [path],
            |r| {
                Ok((
                    threat_row(r)?,
                    Stamp {
                        size: r.get(7)?,
                        mtime: r.get(8)?,
                    },
                ))
            },
        )
        .optional()?)
}

/// Look at the `files` not looked at before (or changed since), as
/// Settings' `mode` says (`off`: `None`). `None` too when every file was
/// already known clean: nothing to say. `progress(done, all)` as the
/// antivirus goes; once `cancel` is set the run stops and this is
/// `Err(Cancelled)`.
///
/// What each run says is written as it ends: inside a transaction (a
/// scan's), that is committed and the transaction goes on, so a stop or a
/// crash keeps the files already looked at and the write lock is let go
/// between runs.
pub fn check(
    conn: &Connection,
    files: &[PathBuf],
    mode: &str,
    cancel: &Cancel,
    mut progress: impl FnMut(usize, usize),
) -> Result<Option<AvCheck>, Error> {
    if mode == "off" {
        return Ok(None);
    }
    let mut todo: Vec<PathBuf> = Vec::new();
    let mut stamps: std::collections::HashMap<PathBuf, Stamp> = Default::default();
    let mut flagged: Vec<String> = Vec::new();
    {
        let mut clean = conn.prepare("SELECT disk_size, mtime FROM av_checked WHERE path = ?1")?;
        for f in files {
            let (Some(stamp), Some(p)) = (Stamp::of(f), f.to_str()) else {
                continue;
            };
            match threat_at(conn, p)? {
                Some((t, s)) if s == stamp && t.state != "deleted" => {
                    flagged.push(p.to_owned());
                    continue;
                }
                // Changed since (or gone and back): look again.
                Some(_) => {
                    conn.execute("DELETE FROM av_threats WHERE path = ?1", [p])?;
                }
                None => {}
            }
            let known = clean
                .query_row([p], |r| {
                    Ok(Stamp {
                        size: r.get(0)?,
                        mtime: r.get(1)?,
                    })
                })
                .optional()?;
            if known != Some(stamp) {
                stamps.insert(f.clone(), stamp);
                todo.push(f.clone());
            }
        }
    }
    if todo.is_empty() && flagged.is_empty() {
        return Ok(None);
    }
    let mut out = AvCheck {
        mode: mode.to_owned(),
        ..AvCheck::default()
    };
    if !todo.is_empty() {
        match super::detect() {
            None => out.unchecked = todo.len(),
            Some(engine) => {
                out.engine = Some(engine.name().to_owned());
                let state = if mode == "warn" { "warned" } else { "held" };
                let all = todo.len();
                let mut done = 0;
                for chunk in super::chunks(&todo, |p| stamps[p].size) {
                    let paths: Vec<&Path> = chunk.iter().map(PathBuf::as_path).collect();
                    let n = chunk.len();
                    let v = engine.scan_watched(&paths, cancel, &mut |pct| {
                        progress(done + (pct / 100.0 * n as f64) as usize, all)
                    });
                    cancel.check()?;
                    done += n;
                    if v.state == super::State::Error {
                        out.unchecked += n;
                        out.error.get_or_insert(v.detail);
                    } else {
                        out.checked += n;
                        record(conn, &engine, state, &paths, &v, &stamps, &mut flagged)?;
                    }
                    if !conn.is_autocommit() {
                        conn.execute_batch("COMMIT; BEGIN IMMEDIATE")?;
                    }
                    progress(done, all);
                }
            }
        }
    }
    for p in &flagged {
        if let Some((t, _)) = threat_at(conn, p)?
            && (t.state == "held" || t.state == "warned")
        {
            out.threats.push(t);
        }
    }
    Ok(Some(out))
}

/// Write what the antivirus said about one run's `paths`.
fn record(
    conn: &Connection,
    engine: &super::Engine,
    state: &str,
    paths: &[&Path],
    v: &super::Verdict,
    stamps: &std::collections::HashMap<PathBuf, Stamp>,
    flagged: &mut Vec<String>,
) -> Result<(), Error> {
    let mut hits: Vec<(&Path, &str)> = Vec::new();
    for f in &v.findings {
        if let Some(owner) = super::owner(&f.path, paths)
            && !hits.iter().any(|(p, _)| *p == owner)
        {
            hits.push((owner, &f.threat));
        }
    }
    for p in paths {
        let s = stamps[*p];
        let key = p.to_string_lossy();
        match hits.iter().find(|(h, _)| h == p) {
            Some((_, threat)) => {
                conn.execute(
                    concat!(
                        "INSERT OR REPLACE INTO av_threats
                             (path, disk_size, mtime, threat, engine, found_at, state)
                             VALUES (?1, ?2, ?3, ?4, ?5, ",
                        crate::db::now!(),
                        ", ?6)"
                    ),
                    params![key, s.size, s.mtime, threat, engine.name(), state],
                )?;
                conn.execute("DELETE FROM av_checked WHERE path = ?1", [&key])?;
                flagged.push(key.into_owned());
            }
            None => {
                conn.execute(
                    concat!(
                        "INSERT OR REPLACE INTO av_checked
                             (path, disk_size, mtime, engine, checked_at)
                             VALUES (?1, ?2, ?3, ?4, ",
                        crate::db::now!(),
                        ")"
                    ),
                    params![key, s.size, s.mtime, engine.name()],
                )?;
            }
        }
    }
    Ok(())
}
