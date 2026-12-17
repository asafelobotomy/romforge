//! Making a change of [`super::prepare`]'s, journaled in `save_edits`
//! (migration 56): a new card or GCI is written beside its place
//! (`.<name>.romforge-part`), read back and compared, and only then put in
//! place; what it replaces, or what is deleted, goes to the trash
//! (`.romforge-trash/save-edit-<id>/<its full path>`). Undo takes the last
//! change of a system back: what it wrote to the trash too, what it took
//! out back in its place.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, params};

use super::Change;
use crate::Error;
use crate::home::Home;

fn fail(why: impl Into<String>) -> Error {
    Error::Launch(why.into())
}

/// `p` in the trash of edit `id`, by its full path.
fn trashed(home: &Home, id: i64, tag: &str, p: &Path) -> PathBuf {
    let rel = p.strip_prefix("/").unwrap_or(p);
    home.trash().join(format!("save-edit-{id}{tag}")).join(rel)
}

/// Move a file or folder, across drives if need be, never over anything.
fn move_any(from: &Path, to: &Path) -> Result<(), Error> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    match crate::organize::rename_noreplace(from, to) {
        Err(e) if e.kind() == std::io::ErrorKind::CrossesDevices => {
            if from.is_dir() {
                crate::home::move_tree(from, to).map(|_| ())
            } else {
                crate::organize::copy_checked(from, to)?;
                std::fs::remove_file(from).map_err(Error::from)
            }
        }
        r => r.map_err(Error::from),
    }
}

/// Write `bytes` beside `target` and read them back: the part file, once
/// it holds exactly them.
fn write_part(target: &Path, bytes: &[u8]) -> Result<PathBuf, Error> {
    let name = target.file_name().unwrap_or_default().to_string_lossy();
    let part = target.with_file_name(crate::layout::part(&name));
    std::fs::write(&part, bytes)?;
    if std::fs::read(&part).ok().as_deref() != Some(bytes) {
        let _ = std::fs::remove_file(&part);
        return Err(fail(format!(
            "{} didn't read back as written: nothing changed",
            target.display()
        )));
    }
    Ok(part)
}

/// Make `change` on `system`'s saves, said as `says`. Returns its id.
pub fn apply(
    conn: &Connection,
    home: &Home,
    system: &str,
    change: &Change,
    says: &str,
) -> Result<i64, Error> {
    let target = change.target();
    let part = match change {
        Change::Write { bytes, .. } => Some(write_part(target, bytes)?),
        Change::Remove { .. } => None,
    };
    let journaled = conn
        .execute(
            concat!(
                "INSERT INTO save_edits (system, said, target, created_at) VALUES (?1, ?2, ?3, ",
                crate::db::now!(),
                ")"
            ),
            params![system, says, target.to_string_lossy()],
        )
        .map(|_| conn.last_insert_rowid());
    let id = match journaled {
        Ok(id) => id,
        Err(e) => {
            if let Some(p) = &part {
                let _ = std::fs::remove_file(p);
            }
            return Err(e.into());
        }
    };
    if target.symlink_metadata().is_ok() {
        // Journaled before the move: a crash between the two leaves a row
        // whose trashed file is missing, which undo refuses.
        let t = trashed(home, id, "", target);
        let moved = conn
            .execute(
                "UPDATE save_edits SET trashed = ?1 WHERE edit_id = ?2",
                params![t.to_string_lossy(), id],
            )
            .map_err(Error::from)
            .and_then(|_| move_any(target, &t));
        if let Err(e) = moved {
            let _ = conn.execute("DELETE FROM save_edits WHERE edit_id = ?1", [id]);
            if let Some(p) = &part {
                let _ = std::fs::remove_file(p);
            }
            return Err(e);
        }
    }
    if let Some(p) = part {
        crate::organize::rename_noreplace(&p, target)?;
    }
    Ok(id)
}

/// Take back the last change to `system`'s saves. Returns what it said.
pub fn undo(conn: &Connection, home: &Home, system: &str) -> Result<String, Error> {
    let (id, said, target, was): (i64, String, String, Option<String>) = conn
        .query_row(
            "SELECT edit_id, said, target, trashed FROM save_edits
              WHERE system = ?1 COLLATE NOCASE AND undone_at IS NULL ORDER BY edit_id DESC LIMIT 1",
            [system],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .map_err(|_| fail(format!("no change to {system}'s saves to undo")))?;
    let target = PathBuf::from(target);
    if let Some(w) = &was
        && Path::new(w).symlink_metadata().is_err()
    {
        return Err(fail(
            "what it replaced was deleted with the trash: the change can't be undone",
        ));
    }
    if target.symlink_metadata().is_ok() {
        move_any(&target, &trashed(home, id, "-undone", &target))?;
    }
    if let Some(w) = was {
        move_any(Path::new(&w), &target)?;
    }
    conn.execute(
        concat!(
            "UPDATE save_edits SET undone_at = ",
            crate::db::now!(),
            " WHERE edit_id = ?1"
        ),
        [id],
    )?;
    Ok(said)
}

/// The last change to `system`'s saves that undo would take back.
pub fn last(conn: &Connection, system: &str) -> Option<String> {
    conn.query_row(
        "SELECT said FROM save_edits WHERE system = ?1 COLLATE NOCASE AND undone_at IS NULL
          ORDER BY edit_id DESC LIMIT 1",
        [system],
        |r| r.get(0),
    )
    .ok()
}
