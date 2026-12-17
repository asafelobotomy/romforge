//! Milestone 20, step 3: doing what an import plan says (`import.rs`).

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use rusqlite::{Connection, params};

use super::digest;
use super::import::{Imported, Match, TargetState, plan};
use super::places::is_zip;
use super::walk::{Progress, SourceId, walk};
use crate::Error;
use crate::home::Home;
use crate::launch::Env;

/// Do what [`plan`] says, plus the name-only files whose `shown` is in
/// `also`. Returns what was written; the batch is journaled for [`undo`].
/// `progress` counts both passes: reading every file, then copying.
#[allow(clippy::too_many_arguments)]
pub fn apply(
    conn: &Connection,
    dir: &Path,
    home: &Home,
    env: &Env,
    paths: &[PathBuf],
    also: &[String],
    move_originals: bool,
    progress: &mut Progress,
) -> Result<Imported, Error> {
    let plan = plan(dir, home, env, paths, &mut |n, all, f| progress(n, 2 * all, f))?;
    let originals = if move_originals {
        super::originals::taken(&plan, also)
    } else {
        Vec::new()
    };
    let mut wanted: BTreeMap<SourceId, (String, Vec<PathBuf>, bool)> = BTreeMap::new();
    let mut taken: HashSet<PathBuf> = HashSet::new();
    for f in &plan.files {
        let picked = f.matched.placed() || (f.matched == Match::NameOnly && also.contains(&f.shown));
        let places: Vec<PathBuf> = f
            .targets
            .iter()
            .filter(|t| picked && t.state == TargetState::New && taken.insert(t.place.clone()))
            .map(|t| t.place.clone())
            .collect();
        if !places.is_empty() {
            wanted.insert(
                f.source.clone(),
                (f.sha1.clone(), places, f.matched == Match::NameOnly),
            );
        }
    }
    let mut done = Imported {
        written: 0,
        moved: 0,
        linked: 0,
        batch: None,
    };
    if wanted.is_empty() && originals.is_empty() {
        return Ok(done);
    }
    conn.execute(
        concat!(
            "INSERT INTO firmware_batches (created_at) VALUES (",
            crate::db::now!(),
            ")"
        ),
        [],
    )?;
    let batch = conn.last_insert_rowid();
    done.batch = Some(batch);
    let journal = |p: &Path, picked: bool| -> Result<(), Error> {
        conn.execute(
            "INSERT OR IGNORE INTO firmware_outputs (batch_id, path, picked) VALUES (?1, ?2, ?3)",
            params![batch, p.to_string_lossy(), picked],
        )?;
        Ok(())
    };
    let mut skipped = Vec::new();
    let mut failure = None;
    walk(
        paths,
        &|name| is_zip(name),
        &mut |id, r, _| {
            let Some((sha1, places, picked)) = wanted.get(id) else {
                return Ok(());
            };
            let first = &places[0];
            if let Some(dir) = first.parent() {
                std::fs::create_dir_all(dir)?;
            }
            write_once(first, r)?;
            journal(first, *picked)?;
            if digest(first).is_none_or(|d| d.sha1 != *sha1) {
                std::fs::remove_file(first)?;
                return Err(Error::Launch(format!(
                    "{} didn't read back the same",
                    first.display()
                )));
            }
            done.written += 1;
            for p in &places[1..] {
                if let Some(dir) = p.parent() {
                    std::fs::create_dir_all(dir)?;
                }
                if std::fs::hard_link(first, p).is_err() {
                    write_once(p, &mut std::fs::File::open(first)?)?;
                }
                journal(p, *picked)?;
                done.linked += 1;
            }
            Ok(())
        },
        &mut skipped,
        &mut |n, all, f| progress(all + n, 2 * all, f),
    );
    if let Some((what, why)) = skipped.into_iter().next() {
        failure = Some(Error::Launch(format!("{what}: {why}")));
    }
    if failure.is_none() {
        done.moved = super::originals::trash(conn, home, batch, &originals)?;
    }
    match failure {
        Some(e) if done.written == 0 => Err(e),
        _ => Ok(done),
    }
}

/// Write `path` from `r` without ever replacing a file there.
fn write_once(path: &Path, r: &mut dyn std::io::Read) -> Result<(), Error> {
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    if let Err(e) = std::io::copy(r, &mut f) {
        drop(f);
        let _ = std::fs::remove_file(path);
        return Err(e.into());
    }
    Ok(())
}
