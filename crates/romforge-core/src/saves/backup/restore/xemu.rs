//! Restoring xemu's saves: the save is in its hard disk image, so the one
//! there now is copied out to the trash (`save-restore-<id>/<image>/UDATA/
//! <title ID>/`) and the copy is written in (`super::super::xemu::put`).
//! Undo copies the restored one out to the trash too and writes the one it
//! replaced back in, or takes the restored one out when it replaced none.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, params};

use super::super::xemu::{Disk, put};
use super::{RestorePlan, trashed};
use crate::Error;
use crate::home::Home;
use crate::launch::existing::UserDirs;

/// The save folder (`UDATA/<title ID>`) at the end of `target`.
fn save_of(target: &Path) -> PathBuf {
    let parts: Vec<_> = target.iter().collect();
    parts[parts.len().saturating_sub(2)..].iter().collect()
}

/// Copy `save`, as it is in the disk now, to `to`.
fn copy_out(home: &Home, user: Option<&UserDirs>, save: &Path, to: &Path) -> Result<(), Error> {
    let Some(d) = Disk::open(home, user)? else {
        return Err(Error::Launch("xemu has no hard disk image".into()));
    };
    d.copy_out(save, to)
}

pub(super) fn apply(
    conn: &Connection,
    home: &Home,
    user: Option<&UserDirs>,
    plan: &RestorePlan,
) -> Result<i64, Error> {
    conn.execute(
        concat!(
            "INSERT INTO save_restores (emulator, target, created_at) VALUES ('xemu', ?1, ",
            crate::db::now!(),
            ")"
        ),
        [plan.to.to_string_lossy()],
    )?;
    let id = conn.last_insert_rowid();
    let mut t = None;
    let done = (|| {
        if plan.replaces {
            let at = trashed(home, id, "", &plan.to);
            t = Some(at.clone());
            copy_out(home, user, &plan.save, &at)?;
            conn.execute(
                "UPDATE save_restores SET trashed = ?1 WHERE restore_id = ?2",
                params![at.to_string_lossy(), id],
            )?;
        }
        put(home, user, &plan.save, Some(&plan.from))
    })();
    if let Err(e) = done {
        // The disk is as it was: nothing to undo.
        let _ = conn.execute("DELETE FROM save_restores WHERE restore_id = ?1", [id]);
        if let Some(t) = t {
            let _ = std::fs::remove_dir_all(t);
        }
        return Err(e);
    }
    Ok(id)
}

pub(super) fn undo(
    conn: &Connection,
    home: &Home,
    user: Option<&UserDirs>,
    id: i64,
    target: &str,
    was: Option<&str>,
) -> Result<PathBuf, Error> {
    let target = PathBuf::from(target);
    if let Some(w) = was
        && !Path::new(w).is_dir()
    {
        return Err(Error::Launch(
            "the save it replaced was deleted with the trash: the restore can't be undone".into(),
        ));
    }
    let save = save_of(&target);
    copy_out(home, user, &save, &trashed(home, id, "-undone", &target))?;
    put(home, user, &save, was.map(Path::new))?;
    conn.execute(
        concat!(
            "UPDATE save_restores SET undone_at = ",
            crate::db::now!(),
            " WHERE restore_id = ?1"
        ),
        [id],
    )?;
    Ok(target)
}
