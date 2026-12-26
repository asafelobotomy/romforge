//! A copy of `Saves/` in a second folder: one a sync program watches
//! (Syncthing, a cloud drive's folder), or another disk. romforge copies
//! files itself and talks to no service (house rule 7).
//!
//! One way at a time. Out ([`plan`] from `Saves/` to the folder): after a
//! game ends and on demand, every file that is new or newer than the
//! folder's goes there. In (the same with the two swapped): only when
//! asked, shown first, for saves another computer put in the folder.
//! Nothing is ever deleted on either side, and a file is only replaced by
//! a newer one: an older save in the folder never overwrites yours.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::Error;

/// Timestamps this close are the same (FAT keeps two seconds).
const SAME: Duration = Duration::from_secs(2);

/// What a copy would write.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize)]
pub struct MirrorPlan {
    pub from: PathBuf,
    pub to: PathBuf,
    /// The files to copy, from `from` (new there, or newer).
    pub files: Vec<PathBuf>,
    pub bytes: u64,
}

/// `folder` as a place for the copy of `saves`: there, and neither inside
/// the other (a copy would copy itself).
pub fn check(saves: &Path, folder: &Path) -> Result<PathBuf, Error> {
    let bad = |m: String| Error::Settings(m);
    let folder = std::fs::canonicalize(folder).map_err(|e| bad(format!("{}: {e}", folder.display())))?;
    if !folder.is_dir() {
        return Err(bad(format!("{} is not a folder", folder.display())));
    }
    let saves = std::fs::canonicalize(saves).unwrap_or_else(|_| saves.to_path_buf());
    if folder.starts_with(&saves) || saves.starts_with(&folder) {
        return Err(bad(format!(
            "{} and {} are inside one another: pick a folder of its own for the copy",
            folder.display(),
            saves.display()
        )));
    }
    Ok(folder)
}

fn modified(p: &Path) -> Option<(SystemTime, u64)> {
    let m = std::fs::metadata(p).ok()?;
    Some((m.modified().ok()?, m.len()))
}

/// The files under `from` that `to` lacks or has an older copy of, for
/// the copy out of `Saves/`.
pub fn plan(from: &Path, to: &Path) -> Result<MirrorPlan, Error> {
    plan_with(from, to, true)
}

/// The same for the copy in: only what is new or newer than yours. A
/// save written at the same time as yours (within [`SAME`]) stays out,
/// whatever its size.
pub fn plan_in(from: &Path, to: &Path) -> Result<MirrorPlan, Error> {
    plan_with(from, to, false)
}

fn plan_with(from: &Path, to: &Path, same_time_wins: bool) -> Result<MirrorPlan, Error> {
    let mut p = MirrorPlan {
        from: from.to_path_buf(),
        to: to.to_path_buf(),
        ..MirrorPlan::default()
    };
    if !from.is_dir() {
        return Ok(p);
    }
    for e in walkdir::WalkDir::new(from).sort_by_file_name() {
        let e = e.map_err(|e| Error::Settings(e.to_string()))?;
        // Half-written copies (ours and a sync program's) aren't saves.
        let name = e.file_name().to_string_lossy();
        if !e.file_type().is_file() || name.ends_with(".part") || name.starts_with(".syncthing.") {
            continue;
        }
        let Ok(rel) = e.path().strip_prefix(from) else {
            continue;
        };
        let Some((when, len)) = modified(e.path()) else {
            continue;
        };
        let newer = match modified(&to.join(rel)) {
            None => true,
            // Newer; or written at the same time and not the same, which
            // only the copy out settles (yours go out, never the other way).
            Some((theirs, their_len)) => {
                when > theirs + SAME || (same_time_wins && their_len != len && when + SAME >= theirs)
            }
        };
        if newer {
            p.files.push(rel.to_path_buf());
            p.bytes += len;
        }
    }
    Ok(p)
}

/// Copy `p`'s files, each written beside its place and renamed when
/// whole, with its time kept. Returns how many were copied.
pub fn apply(p: &MirrorPlan) -> Result<usize, Error> {
    for rel in &p.files {
        let (src, dst) = (p.from.join(rel), p.to.join(rel));
        if let Some(dir) = dst.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut part = dst.clone().into_os_string();
        part.push(".part");
        let part = PathBuf::from(part);
        std::fs::copy(&src, &part)?;
        if let Ok(when) = std::fs::metadata(&src).and_then(|m| m.modified()) {
            let times = std::fs::FileTimes::new().set_modified(when);
            let _ = std::fs::File::options()
                .write(true)
                .open(&part)
                .and_then(|f| f.set_times(times));
        }
        std::fs::rename(&part, &dst)?;
    }
    Ok(p.files.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(p: &Path, text: &str, age: u64) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
        let when = SystemTime::now() - Duration::from_secs(age);
        let f = std::fs::File::options().write(true).open(p).unwrap();
        f.set_modified(when).unwrap();
    }

    #[test]
    fn new_and_newer_files_are_copied_and_nothing_older_replaces_a_save() {
        let t = tempfile::tempdir().unwrap();
        let (saves, copy) = (t.path().join("Saves"), t.path().join("Copy"));
        std::fs::create_dir_all(&copy).unwrap();
        write(&saves.join("snes/Chrono.srm"), "new", 10);
        write(&saves.join("snes/states/Chrono.state"), "state", 10);
        write(&saves.join("snes/half.srm.part"), "x", 10);
        write(&saves.join("gba/Old.sav"), "mine, newer", 10);
        write(&copy.join("gba/Old.sav"), "theirs, older", 500);
        write(&copy.join("gba/Other.sav"), "from another computer", 5);

        let out = plan(&saves, &copy).unwrap();
        assert_eq!(out.files.len(), 3, "{:?}", out.files);
        assert_eq!(apply(&out).unwrap(), 3);
        assert_eq!(
            std::fs::read_to_string(copy.join("gba/Old.sav")).unwrap(),
            "mine, newer"
        );
        assert!(copy.join("snes/states/Chrono.state").is_file());
        assert!(!copy.join("snes/half.srm.part").exists());
        assert!(
            plan(&saves, &copy).unwrap().files.is_empty(),
            "times kept: nothing again"
        );

        // Written at the same time, not the same: mine goes out, and
        // theirs never comes in over it.
        write(&saves.join("gba/Same.sav"), "mine, longer", 60);
        write(&copy.join("gba/Same.sav"), "theirs", 61);
        assert_eq!(
            plan(&saves, &copy).unwrap().files,
            [PathBuf::from("gba/Same.sav")]
        );
        assert!(
            !plan_in(&copy, &saves)
                .unwrap()
                .files
                .contains(&PathBuf::from("gba/Same.sav"))
        );
        std::fs::remove_file(saves.join("gba/Same.sav")).unwrap();
        std::fs::remove_file(copy.join("gba/Same.sav")).unwrap();

        // In: only what the other computer added; mine are never replaced.
        let back = plan_in(&copy, &saves).unwrap();
        assert_eq!(back.files, [PathBuf::from("gba/Other.sav")]);
        apply(&back).unwrap();
        assert!(saves.join("gba/Other.sav").is_file());
        assert!(plan(&t.path().join("none"), &copy).unwrap().files.is_empty());
    }

    #[test]
    fn the_copy_needs_a_folder_of_its_own() {
        let t = tempfile::tempdir().unwrap();
        let saves = t.path().join("Saves");
        std::fs::create_dir_all(saves.join("inside")).unwrap();
        std::fs::create_dir_all(t.path().join("Copy")).unwrap();
        assert!(check(&saves, &t.path().join("Copy")).is_ok());
        assert!(check(&saves, &saves.join("inside")).is_err());
        assert!(check(&saves, t.path()).is_err());
        assert!(check(&saves, &t.path().join("nowhere")).is_err());
    }
}
