//! The copy of `Saves/` in a second folder (`saves::mirror`): where it
//! is, and copying out and in.

use std::path::PathBuf;

use crate::saves::mirror::{self, MirrorPlan};
use crate::settings::row;
use crate::{Error, Library};

/// The settings row that holds the folder.
const KEY: &str = "saves_copy_dir";

impl Library {
    /// The folder `Saves/` is copied to, when one is set.
    pub fn saves_copy_dir(&self) -> Result<Option<PathBuf>, Error> {
        Ok(row::get(&self.conn, KEY)?.map(PathBuf::from))
    }

    /// Set the folder (it has to be there, and apart from `Saves/`), or
    /// with none stop copying. The copy made so far stays.
    pub fn set_saves_copy_dir(&self, folder: Option<&std::path::Path>) -> Result<Option<PathBuf>, Error> {
        let folder = match folder {
            Some(f) => {
                let home = self.home.as_ref();
                let home =
                    home.ok_or_else(|| Error::Settings("no RomForge folder: create one first".into()))?;
                Some(mirror::check(&home.saves(), f)?)
            }
            None => None,
        };
        row::put(&self.conn, KEY, folder.as_ref().and_then(|f| f.to_str()))?;
        Ok(folder)
    }

    /// What copying would write: out to the folder, or (`pull`) in from
    /// it; with `apply`, copied. With no folder set, nothing.
    pub fn saves_copy(&self, pull: bool, apply: bool) -> Result<MirrorPlan, Error> {
        let (Some(folder), Some(home)) = (self.saves_copy_dir()?, &self.home) else {
            return Ok(MirrorPlan::default());
        };
        if !folder.is_dir() {
            return Err(Error::Settings(format!(
                "the folder for the copy of your saves, {}, isn't there (a drive not plugged in?)",
                folder.display()
            )));
        }
        let saves = home.saves();
        let plan = if pull {
            mirror::plan(&folder, &saves)?
        } else {
            mirror::plan(&saves, &folder)?
        };
        if apply {
            mirror::apply(&plan)?;
        }
        Ok(plan)
    }
}
