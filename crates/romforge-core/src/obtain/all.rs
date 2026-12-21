//! Install all: every known emulator that isn't installed, or only what
//! the library's identified games need, each from where its own button
//! on the Emulators page gets it (its official AppImage, else its Flatpak;
//! a RetroArch core from the buildbot). Discontinued emulators and ones
//! with nowhere to come from are left out, with why.
//!
//! For the games (every platform with at least one ROM, identified or
//! not): when nothing installed plays a platform (an emulator you added,
//! one of its standalone emulators, or RetroArch with one of its cores),
//! its first standalone emulator romforge can install (Play tries those
//! first: they are made for it). And every platform RetroArch plays gets
//! RetroArch (when missing) and its best core the buildbot has, standalone
//! emulator or not, so RetroArch can always play it too.

use crate::launch::{self, Env, FlatpakFrom, KnownEmulator, RETROARCH, UserEmulator};
use crate::systems::System;

use super::{CoreList, flathub::flatpak_tool};

/// What a step installs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum InstallKind {
    /// An emulator's Flatpak, into the user's Flatpak installation.
    Flatpak,
    /// An emulator's official AppImage, into `RomForge/Emulators/`.
    Appimage,
    /// A RetroArch core, into `RomForge/Emulators/cores/`.
    Core,
}

/// One thing to install.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct InstallStep {
    pub kind: InstallKind,
    /// The emulator's name (`emulator list`), or the core's.
    pub name: String,
    pub label: String,
    /// Where it comes from, for the user ("Flathub", ...).
    pub source: &'static str,
    /// Made by its developers (a Flatpak by others is not).
    pub official: bool,
    /// It replaces a Flatpak of it that isn't its developers'.
    pub replaces: bool,
    /// A core whose licence forbids commercial use (asked about first).
    pub non_commercial: bool,
    /// The platforms of your games it is for (Install for my games).
    pub systems: Vec<&'static str>,
}

/// What can't be installed, and why.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct LeftOut {
    pub label: String,
    pub why: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct InstallPlan {
    pub steps: Vec<InstallStep>,
    pub left_out: Vec<LeftOut>,
}

impl InstallPlan {
    /// `step`, for platform `system` (merged with the same step for
    /// another platform).
    fn add(&mut self, mut step: InstallStep, system: Option<&'static str>) {
        let same = |s: &&mut InstallStep| s.kind == step.kind && s.name == step.name;
        match self.steps.iter_mut().find(same) {
            Some(s) => s.systems.extend(system),
            None => {
                step.systems.extend(system);
                self.steps.push(step);
            }
        }
    }

    fn leave_out(&mut self, label: &str, why: String) {
        self.left_out.push(LeftOut {
            label: label.to_owned(),
            why,
        });
    }
}

/// Every known emulator that isn't installed.
pub fn plan_all(env: &Env) -> InstallPlan {
    let mut plan = InstallPlan::default();
    for e in crate::emusettings::with_settings() {
        if env.find(e).is_some() {
            continue;
        }
        match emulator_step(env, e) {
            Ok(step) => plan.add(step, None),
            Err(why) => plan.leave_out(e.label, why),
        }
    }
    plan
}

/// What the games of `games` (each platform with at least one ROM, and
/// how many) need: its standalone emulator when nothing installed plays
/// it, and, for every platform RetroArch plays, RetroArch and a core.
/// `cores`: the buildbot's list as last fetched.
pub fn plan_for_games(
    env: &Env,
    games: &[(&'static System, usize)],
    users: &[UserEmulator],
    cores: &CoreList,
) -> InstallPlan {
    let mut plan = InstallPlan::default();
    let retroarch = env.find(&RETROARCH).is_some();
    for &(s, _) in games {
        let has_core = s.cores.iter().any(|c| env.core_path(c).is_some());
        let mut why = Vec::new();
        let mut covered = plays(env, users, s, retroarch);
        if !covered && let Some(step) = standalone(env, s, &mut why) {
            plan.add(step, Some(s.name));
            covered = true;
        }
        if s.cores.is_empty() {
            if !covered {
                let why = if why.is_empty() {
                    "no emulator romforge knows plays it".to_owned()
                } else {
                    format!(
                        "none of its emulators can be installed from romforge ({})",
                        why.join("; ")
                    )
                };
                plan.leave_out(s.name, why);
            }
            continue;
        }
        if retroarch && has_core {
            continue;
        }
        // Every platform RetroArch plays gets a core, even when a
        // standalone emulator plays it too.
        let core = if has_core {
            None
        } else {
            match core_step(env, s, cores) {
                Some(c) => Some(c),
                None => {
                    plan.leave_out(s.name, format!("RetroArch core: {}", no_core(env)));
                    continue;
                }
            }
        };
        let ra = if retroarch {
            None
        } else {
            match emulator_step(env, &RETROARCH) {
                Ok(step) => Some(step),
                Err(e) => {
                    plan.leave_out(s.name, format!("RetroArch: {e}"));
                    continue;
                }
            }
        };
        for step in ra.into_iter().chain(core) {
            plan.add(step, Some(s.name));
        }
    }
    plan
}

/// Something installed plays `s`'s games.
fn plays(env: &Env, users: &[UserEmulator], s: &System, retroarch: bool) -> bool {
    users
        .iter()
        .any(|u| u.system == s.key && env.which(&u.program).is_some())
        || s.emulators
            .iter()
            .any(|n| launch::known(n).is_some_and(|e| env.find(e).is_some()))
        || (retroarch && s.cores.iter().any(|c| env.core_path(c).is_some()))
}

/// The first of `s`'s standalone emulators romforge can install; why
/// each other one can't goes into `why`.
fn standalone(env: &Env, s: &System, why: &mut Vec<String>) -> Option<InstallStep> {
    for n in s.emulators {
        // MAME's machine entries are installed as MAME.
        let Some(e) = launch::known(n).and_then(|k| launch::known(k.settings_name())) else {
            continue;
        };
        match emulator_step(env, e) {
            Ok(step) => return Some(step),
            Err(w) => why.push(format!("{}: {w}", e.label)),
        }
    }
    None
}

/// `s`'s best core the buildbot has (its first, before the list is
/// fetched).
fn core_step(env: &Env, s: &System, cores: &CoreList) -> Option<InstallStep> {
    env.home.as_ref()?;
    let name = s
        .cores
        .iter()
        .find(|c| !cores.checked || cores.cores.iter().any(|r| r.name == **c && r.available.is_some()))?;
    let row = cores.cores.iter().find(|r| r.name == *name);
    Some(InstallStep {
        kind: InstallKind::Core,
        name: (*name).to_owned(),
        label: format!("{} core", row.map(|r| r.display_name.as_str()).unwrap_or(name)),
        source: "the libretro buildbot",
        official: true,
        replaces: false,
        non_commercial: row.is_some_and(|r| r.non_commercial),
        systems: Vec::new(),
    })
}

fn no_core(env: &Env) -> String {
    if env.home.is_none() {
        "RetroArch's cores are kept in a RomForge folder; create one first".into()
    } else {
        "the buildbot has none of its cores for this computer".into()
    }
}

/// Where emulator `e` is installed from, as its own button does it: its
/// official AppImage first, else its Flatpak.
fn emulator_step(env: &Env, e: &'static KnownEmulator) -> Result<InstallStep, String> {
    if let Some(last) = e.discontinued {
        return Err(format!(
            "discontinued (last release: {last}): romforge uses yours and never downloads it"
        ));
    }
    let step = |kind, source, official, replaces| InstallStep {
        kind,
        name: e.name.to_owned(),
        label: e.label.to_owned(),
        source,
        official,
        replaces,
        non_commercial: false,
        systems: Vec::new(),
    };
    if e.official_appimage.is_some() && env.home.is_some() {
        return Ok(step(InstallKind::Appimage, "its official AppImage", true, false));
    }
    if e.flatpak.is_some_and(|id| !id.is_empty()) {
        if flatpak_tool(env).is_none() {
            return Err("Flatpak isn't installed on this computer".into());
        }
        let (source, official) = match e.flatpak_from {
            FlatpakFrom::Flathub => ("Flathub", true),
            FlatpakFrom::Own { .. } => ("its developers' own repository", true),
            FlatpakFrom::Fallback | FlatpakFrom::Others => ("Flathub (not official)", false),
        };
        return Ok(step(
            InstallKind::Flatpak,
            source,
            official,
            env.unofficial_flatpak(e),
        ));
    }
    Err(if e.official_appimage.is_some() {
        "its AppImage is kept in a RomForge folder; create one first".into()
    } else {
        "no official Flatpak or AppImage: install it from your distribution".into()
    })
}

#[cfg(test)]
mod tests;
