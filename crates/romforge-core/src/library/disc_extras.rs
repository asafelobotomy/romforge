//! Redump's extras for the library's verified discs ([`crate::discfix`]).

use std::path::PathBuf;

use crate::discfix::{self, Applied, Fix};
use crate::{Error, Library};

/// What the verified discs lack, and the packs that couldn't be fetched.
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct DiscExtras {
    pub fixes: Vec<Fix>,
    pub errors: Vec<String>,
}

impl Library {
    /// Fetch Redump's packs for the systems with verified games (unless
    /// kept and recent, or with `refresh`), then list what each game lacks.
    /// Nothing beside the games is written.
    pub fn disc_extras(&self, refresh: bool) -> Result<DiscExtras, Error> {
        let cache = crate::enrich::default_cache_dir();
        let errors = discfix::ensure_packs(&self.conn, &cache, refresh)?;
        let fixes = discfix::plan(&self.conn, &cache)?;
        Ok(DiscExtras { fixes, errors })
    }

    /// Write what [`Library::disc_extras`] lists from the kept packs (only
    /// the files in `only`, when given), as one batch Undo takes away.
    pub fn apply_disc_extras(&self, only: Option<&[PathBuf]>) -> Result<Applied, Error> {
        let cache = crate::enrich::default_cache_dir();
        let mut fixes = discfix::plan(&self.conn, &cache)?;
        if let Some(only) = only {
            fixes.retain(|f| only.contains(&f.path));
        }
        discfix::apply(&self.conn, &cache, &fixes)
    }
}
