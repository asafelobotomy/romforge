//! Reset romforge: what the owner can wipe, part by part, to start again
//! (Settings' Reset romforge… and the CLI's `reset`). Each part says what
//! it holds before anything goes; [`crate::Library::reset`] removes the
//! parts asked for and nothing else. The RomForge folder itself, its
//! layout and the library database file always stay.

use std::path::Path;

/// One thing Reset romforge can wipe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    Settings,
    Library,
    Games,
    Dats,
    Databases,
    Metadata,
    Bios,
    Saves,
    Emulators,
}

impl Part {
    pub const ALL: [Part; 9] = [
        Part::Settings,
        Part::Library,
        Part::Games,
        Part::Dats,
        Part::Databases,
        Part::Metadata,
        Part::Bios,
        Part::Saves,
        Part::Emulators,
    ];

    /// Its name on the command line and in the app.
    pub fn key(self) -> &'static str {
        match self {
            Part::Settings => "settings",
            Part::Library => "library",
            Part::Games => "games",
            Part::Dats => "dats",
            Part::Databases => "databases",
            Part::Metadata => "metadata",
            Part::Bios => "bios",
            Part::Saves => "saves",
            Part::Emulators => "emulators",
        }
    }

    pub fn parse(s: &str) -> Option<Part> {
        Part::ALL.into_iter().find(|p| p.key().eq_ignore_ascii_case(s))
    }

    pub fn name(self) -> &'static str {
        match self {
            Part::Settings => "Settings",
            Part::Library => "Library list",
            Part::Games => "Games in the RomForge folder",
            Part::Dats => "DATs",
            Part::Databases => "Downloaded databases",
            Part::Metadata => "Metadata, art, manuals and guides",
            Part::Bios => "BIOS files",
            Part::Saves => "Saves, states and screenshots",
            Part::Emulators => "Downloaded emulators and cores",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Part::Settings => {
                "Every setting back to its default: folders, cleanup, display, fullscreen, API keys, \
                 emulator settings and the theme."
            }
            Part::Library => {
                "Forget every scanned folder and the games found in them. Your files stay where they \
                 are; scan or Refresh to list them again."
            }
            Part::Games => "Delete every game file in the RomForge folder's Games/ for good.",
            Part::Dats => {
                "Remove every imported DAT and the serial and clone lists; your games show as \
                 unidentified until you download DATs again."
            }
            Part::Databases => "Delete OpenVGDB, LaunchBox and ScummVM's list, downloaded into Databases/.",
            Part::Metadata => {
                "Forget what Enrich found (facts, credits, Wikidata matches) and delete the art, \
                 videos, manuals and your copies of guides in Media/. Your manual notes stay."
            }
            Part::Bios => "Delete every file in the RomForge folder's Bios/.",
            Part::Saves => "Delete every in-game save, save state and screenshot in Saves/ and Screenshots/.",
            Part::Emulators => {
                "Delete the AppImages, cores and config copies in Emulators/. Flatpak emulators \
                 and your own emulator entries stay."
            }
        }
    }

    /// Whether it deletes files (not only what the library remembers).
    pub fn deletes_files(self) -> bool {
        !matches!(self, Part::Settings | Part::Library)
    }

    /// Whether it can't be had again by downloading or scanning.
    pub fn irreplaceable(self) -> bool {
        matches!(self, Part::Games | Part::Bios | Part::Saves)
    }
}

/// What a part holds now, for the dialog to show before anything goes.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct PartInfo {
    pub part: Part,
    pub key: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub deletes_files: bool,
    pub irreplaceable: bool,
    /// Without a RomForge folder there is no Games/, Bios/, Saves/ or
    /// Emulators/ of romforge's own to empty.
    pub available: bool,
    /// Items: settings changed, files listed, DATs, files on disk…
    pub items: u64,
    /// What its files take on disk.
    pub bytes: u64,
}

/// What a reset did with one part.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Done {
    pub part: Part,
    pub items: u64,
    pub bytes: u64,
    /// Why it stopped, if it did (the other parts still went).
    pub error: Option<String>,
}

/// Files (and links) under `dir`, and their bytes; nothing when it is
/// missing. Links are counted, never followed.
pub fn measure(dir: &Path) -> (u64, u64) {
    walkdir::WalkDir::new(dir)
        .min_depth(1)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| !e.file_type().is_dir())
        .fold((0, 0), |(n, b), e| {
            (n + 1, b + e.metadata().map_or(0, |m| m.len()))
        })
}

/// Delete what is inside `dir`, keeping `dir`. `keep_dirs`: delete the
/// files only, leaving the folders (emulators and launchers expect
/// `Bios/RetroArch/` and the like to be there). Links are removed, never
/// followed. Returns files and bytes deleted; stops at the first error.
pub fn empty_dir(dir: &Path, keep_dirs: bool) -> std::io::Result<(u64, u64)> {
    let (mut files, mut bytes) = (0, 0);
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((0, 0)),
        Err(e) => return Err(e),
    };
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        let meta = std::fs::symlink_metadata(&path)?;
        if meta.is_dir() {
            let (n, b) = if keep_dirs {
                empty_dir(&path, true)?
            } else {
                let got = measure(&path);
                std::fs::remove_dir_all(&path)?;
                got
            };
            files += n;
            bytes += b;
        } else {
            std::fs::remove_file(&path)?;
            files += 1;
            bytes += meta.len();
        }
    }
    Ok((files, bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_parse_by_key() {
        for p in Part::ALL {
            assert_eq!(Part::parse(p.key()), Some(p));
        }
        assert_eq!(Part::parse("BIOS"), Some(Part::Bios));
        assert_eq!(Part::parse("everything"), None);
    }

    #[test]
    fn empty_dir_keeps_the_folder_and_follows_no_link() {
        let t = tempfile::tempdir().unwrap();
        let (dir, outside) = (t.path().join("d"), t.path().join("outside"));
        std::fs::create_dir_all(dir.join("sub/deeper")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(dir.join("a"), "12345").unwrap();
        std::fs::write(dir.join("sub/deeper/b"), "1").unwrap();
        std::fs::write(outside.join("keep"), "x").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, dir.join("sub/link")).unwrap();

        assert_eq!(measure(&dir).0, if cfg!(unix) { 3 } else { 2 });
        let (files, _) = empty_dir(&dir, true).unwrap();
        assert_eq!(files, if cfg!(unix) { 3 } else { 2 });
        assert!(dir.join("sub/deeper").is_dir(), "folders stay");
        assert!(outside.join("keep").is_file(), "a link's target stays");

        std::fs::write(dir.join("sub/c"), "1").unwrap();
        empty_dir(&dir, false).unwrap();
        assert!(dir.is_dir() && std::fs::read_dir(&dir).unwrap().next().is_none());
        assert_eq!(empty_dir(&t.path().join("missing"), false).unwrap(), (0, 0));
    }
}
