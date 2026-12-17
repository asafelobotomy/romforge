//! Where an emulator's save folders are read from for [`super::run`]: a
//! data tree on disk (RPCS3, Cemu, the 3DS emulators, Dolphin's Wii NAND),
//! or xemu's hard disk image ([`super::xemu`]). Only ever read.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::{contents, xemu};
use crate::Error;
use crate::home::Home;
use crate::launch::existing::UserDirs;
use crate::launch::{SaveTree, save_tree};

/// Each file of a save folder (its path below it) → (size, SHA1).
pub(super) type Contents = BTreeMap<PathBuf, (u64, String)>;

/// A place holding save folders.
pub(super) trait Source {
    /// The system its saves belong to (their folder in `Saves/`).
    fn system(&self) -> &'static str;
    /// Each save folder, as its path in the source.
    fn folders(&self) -> Result<Vec<PathBuf>, Error>;
    fn contents(&self, save: &Path) -> Result<Contents, Error>;
    /// Copy the file `rel` of `save` to `to` (a new file).
    fn copy(&self, save: &Path, rel: &Path, to: &Path) -> Result<(), Error>;
    /// Where `save` is now (`None`: gone).
    fn place(&self, save: &Path) -> Option<PathBuf>;
    /// The game's name, when the save says it.
    fn title(&self, _save: &Path) -> Option<String> {
        None
    }
    /// Whether a copy can be put back (`restore`).
    fn restorable(&self) -> bool {
        true
    }
}

/// `name`'s source of saves kept outside `Saves/`, if it has one.
pub(super) fn open(
    home: &Home,
    name: &str,
    user: Option<&UserDirs>,
) -> Result<Option<Box<dyn Source>>, Error> {
    if name == "xemu" {
        return Ok(xemu::Disk::open(home, user)?.map(|d| Box::new(d) as Box<dyn Source>));
    }
    Ok(save_tree(name, home, user).map(|t| Box::new(t) as Box<dyn Source>))
}

impl Source for SaveTree {
    fn system(&self) -> &'static str {
        self.system
    }

    fn folders(&self) -> Result<Vec<PathBuf>, Error> {
        Ok(SaveTree::folders(self))
    }

    fn contents(&self, save: &Path) -> Result<Contents, Error> {
        contents(&self.root.join(save))
    }

    fn copy(&self, save: &Path, rel: &Path, to: &Path) -> Result<(), Error> {
        Ok(crate::organize::copy_checked(
            &self.root.join(save).join(rel),
            to,
        )?)
    }

    fn place(&self, save: &Path) -> Option<PathBuf> {
        Some(self.root.join(save)).filter(|s| s.is_dir())
    }
}
