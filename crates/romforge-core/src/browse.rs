//! A folder's contents, for the desktop's own file picker (a game pad can't
//! use the system's, which is a window of its own). Only looks: nothing is
//! opened, read or changed.

use std::path::{Path, PathBuf};

use crate::Error;

/// One file or folder.
#[derive(Debug, PartialEq, Eq, serde::Serialize)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub dir: bool,
    pub size: u64,
}

/// A folder to start from.
#[derive(Debug, PartialEq, Eq, serde::Serialize)]
pub struct Place {
    pub name: String,
    pub path: PathBuf,
}

/// What [`list`] found.
#[derive(Debug, serde::Serialize)]
pub struct Folder {
    pub path: PathBuf,
    pub parent: Option<PathBuf>,
    /// Folders first, then files, by name; hidden ones are left out.
    pub entries: Vec<Entry>,
    /// How many entries past [`MOST`] were left out.
    pub more: usize,
    pub places: Vec<Place>,
}

/// The most entries listed at once.
pub const MOST: usize = 2000;

/// The folders in `dir` (the home folder without one) and, with `files`,
/// its files: only those ending in one of `extensions` when there are any.
/// `places`: folders to offer besides the home folder and the drives. A
/// path that isn't a folder (a file picked last time) lists the nearest
/// folder above it.
pub fn list(
    dir: Option<&Path>,
    files: bool,
    extensions: &[String],
    places: Vec<Place>,
) -> Result<Folder, Error> {
    let home = std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from);
    let asked = dir.filter(|d| d.is_absolute()).unwrap_or(&home);
    let path = asked
        .ancestors()
        .find(|p| p.is_dir())
        .unwrap_or(Path::new("/"))
        .to_owned();
    let wanted = |name: &str| {
        extensions.is_empty()
            || Path::new(name)
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| extensions.iter().any(|x| x.eq_ignore_ascii_case(e)))
    };
    let read = std::fs::read_dir(&path)
        .map_err(|e| Error::Settings(format!("{} can't be opened: {e}", path.display())))?;
    let mut entries: Vec<Entry> = read
        .filter_map(|e| {
            let e = e.ok()?;
            // A name that isn't UTF-8 can't go to the page and back.
            let name = e.file_name().into_string().ok()?;
            // Followed: a link to a folder is one to go into.
            let meta = std::fs::metadata(e.path()).ok()?;
            let keep =
                !name.starts_with('.') && (meta.is_dir() || (files && meta.is_file() && wanted(&name)));
            keep.then(|| Entry {
                name,
                path: e.path(),
                dir: meta.is_dir(),
                size: if meta.is_dir() { 0 } else { meta.len() },
            })
        })
        .collect();
    entries.sort_by_cached_key(|e| (!e.dir, e.name.to_lowercase(), e.name.clone()));
    let more = entries.len().saturating_sub(MOST);
    entries.truncate(MOST);
    let mut all = vec![Place {
        name: "Home".into(),
        path: home,
    }];
    all.extend(places);
    all.extend(drives(std::env::var("USER").ok().as_deref()));
    all.retain(|p| p.path.is_dir());
    let mut seen = std::collections::HashSet::new();
    all.retain(|p| seen.insert(p.path.clone()));
    Ok(Folder {
        parent: path.parent().map(Path::to_owned),
        path,
        entries,
        more,
        places: all,
    })
}

/// The drives and cards mounted where desktops and SteamOS put them.
fn drives(user: Option<&str>) -> Vec<Place> {
    let mut roots = vec![PathBuf::from("/run/media"), "/media".into(), "/mnt".into()];
    if let Some(user) = user.filter(|u| !u.is_empty()) {
        roots.extend(["/run/media", "/media"].map(|r| Path::new(r).join(user)));
    }
    let mut out: Vec<Place> = roots
        .iter()
        .filter_map(|r| std::fs::read_dir(r).ok())
        .flatten()
        .filter_map(|e| {
            let e = e.ok()?;
            let (name, path) = (e.file_name().into_string().ok()?, e.path());
            // The user's own folder of mounts is a root, not a drive.
            (path.is_dir() && !roots.contains(&path)).then_some(Place { name, path })
        })
        .collect();
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_first_then_the_files_asked_for() {
        let tmp = tempfile::tempdir().unwrap();
        let at = |n: &str| tmp.path().join(n);
        std::fs::create_dir(at("roms")).unwrap();
        std::fs::create_dir(at("Art")).unwrap();
        std::fs::create_dir(at(".hidden")).unwrap();
        for f in ["b.PDF", "a.pdf", "c.txt", ".d.pdf"] {
            std::fs::write(at(f), b"1234").unwrap();
        }
        let names = |f: &Folder| f.entries.iter().map(|e| e.name.clone()).collect::<Vec<_>>();
        let pdf = ["pdf".to_owned()];
        let got = list(Some(tmp.path()), true, &pdf, vec![]).unwrap();
        assert_eq!(names(&got), ["Art", "roms", "a.pdf", "b.PDF"]);
        assert_eq!((got.entries[0].dir, got.entries[2].size), (true, 4));
        assert_eq!(got.parent.as_deref(), tmp.path().parent());
        let got = list(Some(tmp.path()), false, &[], vec![]).unwrap();
        assert_eq!(names(&got), ["Art", "roms"], "only folders");
        // A file, or a folder that is gone: the one above it.
        let got = list(Some(&at("a.pdf")), true, &[], vec![]).unwrap();
        assert_eq!(got.path, tmp.path());
        assert_eq!(names(&got).len(), 5);
    }

    #[test]
    fn a_place_is_offered_once_and_only_when_there() {
        let tmp = tempfile::tempdir().unwrap();
        let place = |p: PathBuf| Place {
            name: "RomForge".into(),
            path: p,
        };
        let places = vec![
            place(tmp.path().to_owned()),
            place(tmp.path().to_owned()),
            place(tmp.path().join("gone")),
        ];
        let got = list(Some(tmp.path()), true, &[], places).unwrap();
        assert_eq!(got.places.iter().filter(|p| p.name == "RomForge").count(), 1);
    }
}
