//! Milestone 5: start a game in RetroArch or a standalone emulator.
//!
//! Which emulator: one you pass by name, else the first that is installed
//! of the system's RetroArch `cores` and then its standalone `emulators`
//! (both columns of `systems.rs`), with your own `emulator add` entries
//! first. RetroArch is found on `PATH` or as the Flatpak
//! `org.libretro.RetroArch`, its cores in the usual core folders.
//!
//! What to start: a game's matched file. A ROM inside a zip/7z is handed to
//! RetroArch as the archive (RetroArch opens archives itself); a standalone
//! emulator gets it only if it is marked as reading archives, since romforge
//! never extracts. For a loose disc set the sheet (`.cue`, `.gdi`, `.m3u`)
//! is started, not a track.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, params};

use crate::{Error, systems};

pub mod bezel;
pub mod controls;
mod emulators;
pub use emulators::*;
mod default;
pub use default::{PlatformEmulator, label, picked as platform_picked, set_picked as set_platform_picked};
pub(crate) use default::{installed as installed_for, platform as platform_emulator};
mod plan;
pub use plan::*;
mod owned;
pub(crate) use owned::files;
pub(crate) use owned::save_trees::{SaveTree, save_tree, xemu_hdd};
pub(crate) use owned::saves::old as old_saves;
pub(crate) use owned::switch;
pub use owned::{ConfigWrite, Format, Prepare, existing, move_in, prepare};
pub(crate) use owned::{managed, merge, read, read_config};
mod plays;
pub use plays::*;
mod sandbox;
mod session;
pub use session::*;
mod cia;
mod merged;
mod refuse;
pub use cia::{CiaInstalled, cia_of, install_cia, installed_app, is_cia, title_of};
mod start;
#[cfg(test)]
use start::start;
mod running;
mod table;
pub use running::{none_running, running};
pub use table::*;
mod helper_run;
mod tools;
pub use tools::*;
mod command;
use command::command;
mod fill;
mod flatpak;
mod gamemode;
mod steam_ra;
pub(crate) use fill::Vars;
use fill::fill;

/// How a program is started.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub enum Runner {
    /// An executable path.
    Program(PathBuf),
    /// `flatpak run <id>`; `command`: the app's own command, from its
    /// `metadata` (for setting its environment, [`command`]).
    Flatpak { id: String, command: Option<String> },
    /// Steam's RetroArch, through its runtime's `run` script
    /// (`launch/steam_ra.rs`).
    SteamRuntime { run: PathBuf, program: PathBuf },
}

/// What [`plan`] decided: run `program` with `args`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct LaunchSpec {
    pub game: String,
    pub system: String,
    pub emulator: String,
    pub rom: PathBuf,
    pub program: PathBuf,
    pub args: Vec<String>,
    /// Set in the emulator's environment.
    pub env: Vec<(String, String)>,
    /// romforge's config for the emulator, written first by
    /// [`Session::start`] (or [`spawn`]).
    pub prepare: Prepare,
    /// The choices passed over before this one, and why (a core without
    /// its BIOS file, one not installed).
    #[serde(default)]
    pub skipped: Vec<String>,
    /// Frame generation for it (`framegen`).
    #[serde(default)]
    pub framegen: crate::framegen::Use,
    /// The filter over its picture (`filters`).
    #[serde(default)]
    pub filter: crate::filters::Use,
}

/// An emulator a user added (`emulator add`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct UserEmulator {
    pub name: String,
    pub system: String,
    pub program: String,
    pub args: Vec<String>,
    pub archives: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct EmulatorStatus {
    pub name: String,
    pub systems: Vec<String>,
    /// How it would be started, if installed.
    pub found: Option<String>,
}

/// Where to look for installed emulators. [`Env::detect`] reads the real
/// environment (`Library::env` adds the RomForge folder and Settings);
/// tests point it elsewhere.
///
/// An emulator is found, in this order: at the path set for it in
/// Settings, on `PATH`, its official AppImage in `emulator_dirs` where the
/// table names one (RPCS3's), as a Flatpak, then in `emulator_dirs` as one
/// of its programs or an AppImage (`<name>*.AppImage`, any case).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Env {
    pub path: Vec<PathBuf>,
    pub core_dirs: Vec<PathBuf>,
    pub flatpak_dirs: Vec<PathBuf>,
    /// `~/Applications`, then `RomForge/Emulators`.
    pub emulator_dirs: Vec<PathBuf>,
    /// The program set in Emulator Settings, by settings name
    /// ([`KnownEmulator::settings_name`]).
    pub user_paths: BTreeMap<String, PathBuf>,
    /// The rest of Emulator Settings, by settings name; missing: the
    /// defaults (fullscreen, no extra arguments).
    pub options: BTreeMap<String, LaunchOptions>,
    /// The RomForge folder: emulators romforge writes a config for run
    /// from their copy in it. `None`: as they are set up.
    pub home: Option<crate::home::Home>,
    /// The folder of downloaded lists holding RetroBIOS's, for the BIOS
    /// check before a game starts (`firmware::gate`); `None`: no check.
    pub firmware_list: Option<PathBuf>,
    /// The user's home and XDG folders, where RPCS3, Cemu and xemu keep the
    /// game data romforge's config points at.
    pub user: Option<existing::UserDirs>,
    /// Steam's RetroArch, when Steam has it (`launch/steam_ra.rs`).
    pub steam_retroarch: Option<crate::steam::apps::SteamRetroArch>,
    /// What emulators that track RetroAchievements sign in with
    /// (milestone 28); `None`: left as they are.
    pub cheevos: Option<crate::cheevos::Signin>,
}

/// How an emulator is started, as set in Emulator Settings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LaunchOptions {
    /// Without its fullscreen flags.
    pub windowed: bool,
    /// Put after the fullscreen flags, before the game's arguments.
    pub args: Vec<String>,
    /// Emulator Settings' keys, by file (each `path` from romforge's
    /// config folder for it): set ones written, unset ones (`remove`) taken
    /// out, so the emulator's own default applies.
    pub config: Vec<ConfigWrite>,
    /// romforge's game pad hotkeys on (`launch::controls` writes what the
    /// emulator needs for them).
    pub hotkeys: bool,
    /// Signed in to RetroAchievements ([`Env::cheevos`]).
    pub cheevos: Option<crate::cheevos::Signin>,
}

impl Env {
    pub fn detect() -> Self {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let path = crate::host::path_dirs();
        let mut core_dirs = Vec::new();
        core_dirs.extend(crate::layout::XDG_CONFIG.dir().map(|c| c.join("retroarch/cores")));
        if let Some(h) = &home {
            core_dirs.push(h.join(format!(".var/app/{RETROARCH_FLATPAK}/config/retroarch/cores")));
        }
        // Arch and Fedora; Debian and Ubuntu by multiarch triplet (an ARM
        // handheld's `aarch64-linux-gnu` too); a local build.
        let triplet = format!("/usr/lib/{}-linux-gnu/libretro", std::env::consts::ARCH);
        for d in [
            "/usr/lib/libretro",
            "/usr/lib64/libretro",
            triplet.as_str(),
            "/usr/local/lib/libretro",
        ] {
            core_dirs.push(crate::host::seen(std::path::Path::new(d)));
        }
        let mut flatpak_dirs = vec![PathBuf::from("/var/lib/flatpak/app")];
        // The user installation: `FLATPAK_USER_DIR`, else XDG's data folder.
        let user_flatpak = std::env::var_os("FLATPAK_USER_DIR")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| crate::layout::XDG_DATA.dir().map(|d| d.join("flatpak")));
        flatpak_dirs.extend(user_flatpak.map(|d| d.join("app")));
        let steam_retroarch = crate::steam::apps::retroarch();
        // Steam's cores last: a core bought there runs in any RetroArch.
        core_dirs.extend(steam_retroarch.as_ref().and_then(|s| s.cores()));
        Env {
            path,
            core_dirs,
            flatpak_dirs,
            emulator_dirs: home.iter().map(|h| h.join("Applications")).collect(),
            user: existing::UserDirs::detect(),
            steam_retroarch,
            ..Env::default()
        }
    }

    /// Also look in a RomForge folder's `Emulators/` (and its `cores/`).
    pub fn with_emulators_dir(mut self, dir: &Path) -> Self {
        self.core_dirs.insert(0, dir.join("cores"));
        self.emulator_dirs.push(dir.to_path_buf());
        self
    }

    pub(crate) fn which(&self, program: &str) -> Option<PathBuf> {
        let p = Path::new(program);
        if p.is_absolute() {
            return is_executable(p).then(|| p.to_path_buf());
        }
        self.path
            .iter()
            .map(|d| d.join(program))
            .find(|c| is_executable(c))
    }

    fn retroarch(&self) -> Option<Runner> {
        self.known(&RETROARCH)
    }

    fn core(&self, name: &str) -> Option<PathBuf> {
        let file = format!("{name}_libretro.{}", std::env::consts::DLL_EXTENSION);
        self.core_dirs.iter().map(|d| d.join(&file)).find(|p| p.is_file())
    }

    /// The program set for `e` in Emulator Settings when it can't be run
    /// (gone, or not executable), said so: it is passed over, never
    /// silently.
    fn ignored_path(&self, e: &KnownEmulator) -> Option<String> {
        let p = self.user_paths.get(e.settings_name())?;
        (!is_executable(p)).then(|| {
            format!(
                "{}: the program set for it, {}, isn't there or can't be run",
                e.name,
                p.display()
            )
        })
    }

    pub(crate) fn known(&self, e: &KnownEmulator) -> Option<Runner> {
        let user = self
            .user_paths
            .get(e.settings_name())
            .filter(|p| is_executable(p));
        // Its official AppImage, where it has one, before its official
        // Flatpak; a Flatpak made by others (Flathub's build of an emulator
        // whose developers make none) only when nothing official is there
        // (`launch/flatpak.rs`).
        let official = || e.official_appimage.and_then(|_| self.in_emulator_dirs(e));
        user.cloned()
            .or_else(|| e.programs.iter().find_map(|p| self.which(p)))
            .or_else(official)
            .map(Runner::Program)
            .or_else(|| self.flatpak(e))
            .or_else(|| self.in_emulator_dirs(e).map(Runner::Program))
            .or_else(|| self.others_flatpak(e))
            .or_else(|| self.steam_runtime(e))
    }

    /// One of `e`'s programs, else its newest-named AppImage, in the first
    /// emulator folder that has either.
    fn in_emulator_dirs(&self, e: &KnownEmulator) -> Option<PathBuf> {
        let prefix = e.appimage.unwrap_or(e.name).to_ascii_lowercase();
        self.emulator_dirs.iter().find_map(|d| {
            if let Some(p) = e.programs.iter().map(|p| d.join(p)).find(|p| is_executable(p)) {
                return Some(p);
            }
            let mut images: Vec<PathBuf> = std::fs::read_dir(d)
                .ok()?
                .filter_map(|f| f.ok().map(|f| f.path()))
                .filter(|p| {
                    let name = p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase());
                    name.is_some_and(|n| n.starts_with(&prefix) && n.ends_with(".appimage"))
                        && is_executable(p)
                })
                .collect();
            images.sort();
            images.pop()
        })
    }
}

pub(crate) fn is_executable(p: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        p.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        p.is_file()
    }
}

/// A known emulator's whole command line: its fullscreen flags (unless set
/// windowed), its config flags (with romforge's config), its BIOS folder's
/// flags (with a RomForge folder), the extra arguments set for it, then its
/// arguments for the game.
fn known_args(e: &KnownEmulator, v: &Vars, o: &LaunchOptions) -> Vec<String> {
    // Always the flags that start the game alone and quit with it; then the
    // window's: leaving the fullscreen ones out isn't enough, as most
    // emulators remember fullscreen from before.
    let window = if o.windowed { e.windowed } else { e.fullscreen };
    let config = if v.config.is_some() {
        fill(e.config, v)
    } else {
        Vec::new()
    };
    let bios = if v.bios.is_some() {
        fill(e.bios, v)
    } else {
        Vec::new()
    };
    e.always
        .iter()
        .chain(window)
        .map(|f| (*f).to_owned())
        .chain(config)
        .chain(bios)
        .chain(o.args.iter().cloned())
        .chain(fill(e.args, v))
        .collect()
}

impl Env {
    /// How `e` would be started, if it is installed.
    pub fn find(&self, e: &KnownEmulator) -> Option<String> {
        self.known(e).map(|r| describe(&r))
    }

    /// Where RetroArch's core `name` is found.
    pub fn core_path(&self, name: &str) -> Option<PathBuf> {
        self.core(name)
    }

    pub(crate) fn options(&self, e: &KnownEmulator) -> LaunchOptions {
        let mut o = self.options.get(e.settings_name()).cloned().unwrap_or_default();
        o.cheevos = self.cheevos.clone();
        o
    }
}

#[cfg(test)]
mod tests;
