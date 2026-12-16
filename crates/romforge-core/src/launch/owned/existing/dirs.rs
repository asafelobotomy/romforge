//! The user's own folders, where emulators keep their usual setup.

use std::path::{Path, PathBuf};

/// The user's home and XDG folders: where emulators keep their usual
/// setup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserDirs {
    pub home: PathBuf,
    pub xdg: Xdg,
}

impl UserDirs {
    /// From `$HOME` and the `$XDG_*` romforge runs with.
    pub fn detect() -> Option<UserDirs> {
        let home = PathBuf::from(std::env::var_os("HOME")?);
        Some(UserDirs {
            xdg: Xdg::detect(&home),
            home,
        })
    }
}

/// The XDG base folders romforge itself runs with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Xdg {
    pub config: PathBuf,
    pub data: PathBuf,
}

impl Xdg {
    pub fn detect(home_dir: &Path) -> Xdg {
        Xdg {
            config: crate::layout::XDG_CONFIG.dir_in(home_dir),
            data: crate::layout::XDG_DATA.dir_in(home_dir),
        }
    }
}
