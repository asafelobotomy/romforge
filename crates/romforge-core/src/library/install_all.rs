//! Install all, Install for my games (`obtain/all.rs`), and the list of
//! emulators by platform with their latest releases.

use std::collections::BTreeMap;

use crate::{Error, Library, launch, obtain, systems};

impl Library {
    /// What Install all would install, or, with `games`, Install for my
    /// games (fetching the buildbot's list of cores first if it never
    /// was).
    pub fn install_plan(&self, games: bool) -> Result<obtain::InstallPlan, Error> {
        let env = self.env()?;
        if !games {
            return Ok(obtain::plan_all(&env));
        }
        let mut cores = self.emulator_cores().ok();
        if cores.as_ref().is_some_and(|c| !c.checked) && self.refresh_emulator_cores().is_ok() {
            cores = self.emulator_cores().ok();
        }
        let cores = cores.unwrap_or(obtain::CoreList {
            checked: false,
            arch: None,
            cores: Vec::new(),
        });
        Ok(obtain::plan_for_games(
            &env,
            &self.platforms_with_games()?,
            &launch::user_emulators(&self.conn)?,
            &cores,
        ))
    }

    /// Install each step of [`Library::install_plan`] (made again, after
    /// fetching the buildbot's list), one after another: a non-commercial
    /// core only with `accept_non_commercial`. `progress(n, total, label)`
    /// before each; one that fails is said in its result and the rest go
    /// on. Returns (label, where it went or why it failed) for each.
    pub fn install_all(
        &self,
        games: bool,
        accept_non_commercial: bool,
        mut progress: impl FnMut(usize, usize, &str),
    ) -> Result<Vec<obtain::CoreDownload>, Error> {
        if games && self.home.is_some() {
            // Without it the list last fetched is used.
            let _ = self.refresh_emulator_cores();
        }
        let plan = self.install_plan(games)?;
        let mut out = Vec::new();
        for (i, s) in plan.steps.iter().enumerate() {
            progress(i, plan.steps.len(), &s.label);
            let r = match s.kind {
                obtain::InstallKind::Appimage => {
                    self.install_appimage(&s.name).map(|p| p.display().to_string())
                }
                obtain::InstallKind::Flatpak => self.install_emulator(&s.name),
                obtain::InstallKind::Core => self.download_core(&s.name, accept_non_commercial),
            };
            out.push((s.label.clone(), r.map_err(|e| e.to_string())));
        }
        Ok(out)
    }

    /// Every emulator romforge knows, grouped by platform.
    pub fn emulator_catalog(&self) -> Result<Vec<obtain::CatalogGroup>, Error> {
        Ok(obtain::catalog(&self.env()?))
    }

    /// Each emulator's latest release as last fetched, or fetched now.
    pub fn emulator_versions(&self, refresh: bool) -> Result<obtain::Versions, Error> {
        let dir = self
            .extdb_dir()
            .ok_or_else(|| Error::Settings("no folder for downloaded lists".into()))?;
        if refresh {
            return obtain::refresh_versions(&dir);
        }
        Ok(obtain::load_versions(&dir))
    }

    /// The platforms with identified games in the library, and how many.
    fn platforms_with_games(&self) -> Result<Vec<(&'static systems::System, usize)>, Error> {
        let mut n: BTreeMap<&'static str, (&'static systems::System, usize)> = BTreeMap::new();
        for row in self.library_view()?.rows.iter().filter(|r| r.playable) {
            if let Some(s) = row.system.as_deref().and_then(systems::by_key) {
                n.entry(s.key).or_insert((s, 0)).1 += 1;
            }
        }
        Ok(n.into_values().collect())
    }
}
