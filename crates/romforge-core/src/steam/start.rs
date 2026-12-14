//! What Steam's shortcut starts: the AppImage, the app, or the Flatpak.

use std::path::{Path, PathBuf};

use crate::Error;

/// The arguments romforge is always started with from Steam.
pub const FULLSCREEN: &str = "--fullscreen";

/// The host's `flatpak`, which a Flatpak romforge's shortcut starts.
const FLATPAK: &str = "/usr/bin/flatpak";

/// A shortcut's `Exe` and `LaunchOptions`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Start {
    pub exe: PathBuf,
    pub args: String,
    /// romforge is a Flatpak: the emulators it starts run outside its
    /// sandbox (`flatpak-spawn --host`), where Steam's Game Mode doesn't
    /// count them as the game (see [`super::FLATPAK_GAME_MODE`]).
    pub flatpak: bool,
}

impl Start {
    /// `exe --fullscreen`.
    pub fn app(exe: &Path) -> Start {
        Start {
            exe: exe.to_path_buf(),
            args: FULLSCREEN.into(),
            flatpak: false,
        }
    }

    /// `flatpak run ID --fullscreen`, `ID` the Flatpak's app ID.
    pub fn flatpak(id: &str) -> Start {
        Start {
            exe: FLATPAK.into(),
            args: format!("run {id} {FULLSCREEN}"),
            flatpak: true,
        }
    }
}

/// What Steam should start: the Flatpak when romforge runs as one (its
/// programs are inside the sandbox, which Steam can't start directly);
/// the AppImage when romforge is one (it is mounted somewhere new on
/// each run); else the app: this program, or the `romforge-app` beside
/// the CLI (packages and builds put both together).
pub fn this_start() -> Result<Start, Error> {
    start_from(|k| std::env::var(k).ok(), std::env::current_exe()?)
}

pub(super) fn start_from(var: impl Fn(&str) -> Option<String>, me: PathBuf) -> Result<Start, Error> {
    if let Some(id) = var("FLATPAK_ID").filter(|v| !v.is_empty()) {
        return Ok(Start::flatpak(&id));
    }
    if let Some(a) = var("APPIMAGE").filter(|v| !v.is_empty()) {
        return Ok(Start::app(Path::new(&a)));
    }
    if me
        .file_name()
        .is_some_and(|n| n.to_string_lossy().starts_with("romforge-cli"))
    {
        let app = me.with_file_name("romforge-app");
        if !app.is_file() {
            return Err(Error::Settings(format!(
                "romforge-app isn't next to {} (Steam starts the app, not the CLI)",
                me.display()
            )));
        }
        return Ok(Start::app(&app));
    }
    Ok(Start::app(&me))
}
