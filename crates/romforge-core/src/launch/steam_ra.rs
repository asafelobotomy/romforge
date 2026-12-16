//! Steam's RetroArch, started outside Steam through Steam Linux Runtime
//! 3.0 ("sniper"), the container Steam itself runs it in
//! (`steam::apps`). It is RetroArch's last choice: one on `PATH`, in
//! `~/Applications` or from Flathub runs without the container. Without
//! the runtime it isn't started, and the reason is said instead.
//!
//! The container shares the home folder; anything else the game needs
//! (its folder on another drive, the RomForge folder, Steam's library
//! when it is outside home) is shared for the run through
//! `STEAM_COMPAT_MOUNTS`. Its `/usr` is the runtime's, so a core from the
//! host's `/usr/lib/libretro` can't load in it and isn't offered.

use std::path::{Path, PathBuf};

use super::{Env, KnownEmulator, RETROARCH, Runner};
use crate::steam::apps::SNIPER_INSTALL;

impl Env {
    /// Steam's RetroArch for `e` (RetroArch only), when Steam has the
    /// runtime too.
    pub(super) fn steam_runtime(&self, e: &KnownEmulator) -> Option<Runner> {
        let s = self
            .steam_retroarch
            .as_ref()
            .filter(|_| e.name == RETROARCH.name)?;
        Some(Runner::SteamRuntime {
            run: s.run.clone()?,
            program: s.program.clone(),
        })
    }

    /// Why RetroArch isn't found, when Steam's is there without its
    /// runtime.
    pub(super) fn steam_retroarch_why(&self) -> Option<String> {
        self.steam_retroarch
            .as_ref()
            .filter(|s| s.run.is_none())
            .map(|_| {
                format!(
                    "RetroArch from Steam needs Steam Linux Runtime 3.0 (sniper) to start outside Steam: \
                     install it from Steam ({SNIPER_INSTALL}), or install RetroArch from Flathub"
                )
            })
    }

    /// Core `name` for RetroArch started by `runner`: in Steam's
    /// container, not one in the host's system folders.
    pub(crate) fn core_for(&self, runner: &Runner, name: &str) -> Option<PathBuf> {
        match runner {
            Runner::SteamRuntime { .. } => {
                let file = format!("{name}_libretro.{}", std::env::consts::DLL_EXTENSION);
                self.core_dirs
                    .iter()
                    .filter(|d| !in_system(d))
                    .map(|d| d.join(&file))
                    .find(|p| p.is_file())
            }
            _ => self.core(name),
        }
    }
}

/// Whether `dir` is in the host's `/usr` (or `/run/host`, the Flatpak's
/// view of it), which the container replaces.
fn in_system(dir: &Path) -> bool {
    dir.starts_with("/usr") || dir.starts_with(crate::host::ROOT)
}

/// The command line for `program` in the runtime: `run -- program args`,
/// with `grants` and the program's folder shared (a path with a colon,
/// which `STEAM_COMPAT_MOUNTS` would split, through its nearest parent
/// without one).
pub(super) fn command(
    run: &Path,
    program: &Path,
    args: Vec<String>,
    grants: &[PathBuf],
    env: &[(String, String)],
) -> (PathBuf, Vec<String>, Vec<(String, String)>) {
    let mut mounts: Vec<String> = Vec::new();
    for g in grants.iter().map(PathBuf::as_path).chain(program.parent()) {
        let Some(m) = g
            .ancestors()
            .find(|a| !a.to_string_lossy().contains(':'))
            .filter(|a| a.is_absolute() && a.parent().is_some())
        else {
            continue;
        };
        let m = m.to_string_lossy().into_owned();
        if !mounts.contains(&m) {
            mounts.push(m);
        }
    }
    let mut env = env.to_vec();
    if let Some(theirs) = std::env::var("STEAM_COMPAT_MOUNTS")
        .ok()
        .filter(|v| !v.is_empty())
    {
        mounts.push(theirs);
    }
    if !mounts.is_empty() {
        env.push(("STEAM_COMPAT_MOUNTS".to_owned(), mounts.join(":")));
    }
    let mut a = vec!["--".to_owned(), program.to_string_lossy().into_owned()];
    a.extend(args);
    (run.to_path_buf(), a, env)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::steam::apps::SteamRetroArch;

    #[test]
    fn steams_retroarch_runs_in_its_runtime_with_the_games_folder_shared() {
        let (run, program) = (
            PathBuf::from("/lib/steamapps/common/SteamLinuxRuntime_sniper/run"),
            PathBuf::from("/lib/steamapps/common/RetroArch/retroarch"),
        );
        let (p, args, env) = command(
            &run,
            &program,
            vec!["-L".into(), "core.so".into(), "/mnt/roms/a.sfc".into()],
            &[PathBuf::from("/mnt/roms"), PathBuf::from("/mnt/x:y/RomForge")],
            &[("A".into(), "1".into())],
        );
        assert_eq!(p, run);
        assert_eq!(
            args,
            [
                "--",
                "/lib/steamapps/common/RetroArch/retroarch",
                "-L",
                "core.so",
                "/mnt/roms/a.sfc"
            ]
        );
        let mounts = env.iter().find(|(k, _)| k == "STEAM_COMPAT_MOUNTS").unwrap();
        assert!(
            mounts
                .1
                .starts_with("/mnt/roms:/mnt:/lib/steamapps/common/RetroArch"),
            "{mounts:?}"
        );
        assert!(env.contains(&("A".into(), "1".into())));
    }

    #[test]
    fn without_the_runtime_it_is_said_not_started() {
        let t = tempfile::tempdir().unwrap();
        let usr = PathBuf::from("/usr/lib/libretro");
        let cores = t.path().join("RetroArch/cores");
        std::fs::create_dir_all(&cores).unwrap();
        std::fs::write(
            cores.join(format!("snes9x_libretro.{}", std::env::consts::DLL_EXTENSION)),
            "",
        )
        .unwrap();
        let mut env = Env {
            core_dirs: vec![usr, cores.clone()],
            steam_retroarch: Some(SteamRetroArch {
                program: t.path().join("RetroArch/retroarch"),
                run: None,
            }),
            ..Env::default()
        };
        assert_eq!(env.retroarch(), None);
        assert!(
            env.steam_retroarch_why()
                .unwrap()
                .contains("steam://install/1628350")
        );

        let run = t.path().join("SteamLinuxRuntime_sniper/run");
        env.steam_retroarch.as_mut().unwrap().run = Some(run.clone());
        let ra = env.retroarch().unwrap();
        assert!(matches!(&ra, Runner::SteamRuntime { run: r, .. } if *r == run));
        assert_eq!(env.steam_retroarch_why(), None);
        assert!(env.core_for(&ra, "snes9x").unwrap().starts_with(&cores));
        assert_eq!(env.core_for(&ra, "bsnes"), None);
    }
}
