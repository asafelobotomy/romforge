//! Files the antivirus flagged, and what the user does with them
//! ([`crate::av::vault`]).

use std::path::{Path, PathBuf};

use crate::av::record::{self, AvCheck, Threat};
use crate::av::vault;
use crate::{Error, Library};

impl Library {
    /// Where a flagged file goes when you quarantine it without oysterAV:
    /// the RomForge folder's `.romforge-quarantine/`, else one beside the
    /// database.
    fn quarantine_dir(&self) -> Option<PathBuf> {
        match &self.home {
            Some(h) => Some(h.quarantine()),
            None => self
                .path
                .as_deref()
                .and_then(Path::parent)
                .map(|d| d.join(crate::layout::QUARANTINE_DIR)),
        }
    }

    /// Flagged files still waiting for a choice, quarantined, or let in
    /// with a warning; `all`: every one ever flagged.
    pub fn threats(&self, all: bool) -> Result<Vec<Threat>, Error> {
        vault::list(&self.conn, all)
    }

    /// Look at files about to be brought in (a BIOS drop), as a scan does.
    pub fn av_check(
        &self,
        files: &[PathBuf],
        progress: impl FnMut(usize, usize),
    ) -> Result<Option<AvCheck>, Error> {
        let mode = crate::settings::load(&self.conn)?.scan_imports;
        record::check(&self.conn, files, &mode, &crate::job::watched(), progress)
    }

    /// A BIOS drop as the antivirus leaves it: `paths` without the files
    /// it holds back, and what it said. `progress(done, all)` as the
    /// antivirus goes (files it already found clean are not counted).
    pub(crate) fn bios_av(
        &self,
        paths: &[PathBuf],
        progress: impl FnMut(usize, usize),
    ) -> Result<(Vec<PathBuf>, Option<AvCheck>), Error> {
        let check = self.av_check(&crate::av::files_under(paths), progress)?;
        let held = check.as_ref().map(AvCheck::held).unwrap_or_default();
        Ok((crate::av::without(paths, &held), check))
    }

    /// `quarantine`, `restore`, `delete` or `allow` flagged file `id`.
    pub fn threat_action(&mut self, id: i64, action: &str) -> Result<Threat, Error> {
        match action {
            "quarantine" => vault::quarantine(&self.conn, id, self.quarantine_dir().as_deref()),
            "restore" => vault::restore(&self.conn, id),
            "delete" => vault::delete(&self.conn, id),
            "allow" => vault::allow(&self.conn, id),
            other => Err(Error::Antivirus(format!(
                "no action {other:?} (quarantine, restore, delete or allow)"
            ))),
        }
    }
}
