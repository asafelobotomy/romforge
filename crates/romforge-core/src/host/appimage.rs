//! romforge's AppImage. Its runtime (sharun, `packaging/appimage`) points
//! romforge at the libraries, drivers and plugins inside the AppImage
//! through the environment: `LIBGL_DRIVERS_PATH`, `VK_DRIVER_FILES`,
//! `__EGL_VENDOR_LIBRARY_DIRS`, `GBM_BACKENDS_PATH`, `GIO_MODULE_DIR`,
//! `GTK_PATH`, `GST_PLUGIN_*`, `OPENSSL_CONF`, its `bin` first on `PATH`
//! and more (read with `SHARUN_PRINTENV=1` from the 0.30.0 AppImage). An
//! emulator that inherits them loads romforge's Mesa and plugins, built
//! for other libraries than its own, or looks for them at a path its
//! Flatpak sandbox doesn't have, and crashes or finds no GPU driver
//! (`flatpak run` drops some, not `LIBGL_DRIVERS_PATH` nor
//! `GBM_BACKENDS_PATH`). So a program romforge starts gets them taken
//! out: a list (`PATH`, `XDG_DATA_DIRS`) loses its AppImage folders, any
//! other variable naming one goes, and so do the runtime's own.

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::Command;

/// The runtime's own variables (uruntime and sharun).
const OWN: &[&str] = &[
    "APPDIR",
    "APPIMAGE",
    "APPIMAGE_ARCH",
    "APPIMAGE_UID",
    "ARG0",
    "ARGV0",
    "OWD",
    "SHARUN_DIR",
    "SHARUN_BIN_NAME",
    "HOSTPATH",
    "HOST_KERNEL_VERSION",
];

/// Lists of folders that were there before the AppImage added to them.
const LISTS: &[&str] = &["PATH", "XDG_DATA_DIRS"];

/// What to change in `vars` (the process's environment) for a program
/// started from the AppImage: `(name, Some(value))` to set, `(name, None)`
/// to take out. Nothing outside an AppImage (no `APPDIR`).
pub(super) fn changes(vars: &[(OsString, OsString)]) -> Vec<(OsString, Option<OsString>)> {
    let get = |k: &str| {
        vars.iter()
            .find(|(n, _)| n == k)
            .map(|(_, v)| v.clone())
            .filter(|v| Path::new(v).is_absolute() && v.len() > 1)
    };
    let roots: Vec<OsString> = ["APPDIR", "SHARUN_DIR"].into_iter().filter_map(get).collect();
    if roots.is_empty() {
        return Vec::new();
    }
    let inside = |p: &[u8]| {
        roots
            .iter()
            .any(|r| Path::new(OsStr::from_bytes(p)).starts_with(r))
    };
    // A path, or a list of them, with one in the AppImage.
    let names = |v: &OsStr| v.as_bytes().split(|&b| b == b':').any(&inside);
    let mut out = Vec::new();
    for (k, v) in vars {
        let key = k.to_string_lossy();
        if OWN.contains(&key.as_ref()) {
            out.push((k.clone(), None));
        } else if !names(v) {
            continue;
        } else if LISTS.contains(&key.as_ref()) {
            let kept: Vec<&[u8]> = v
                .as_bytes()
                .split(|&b| b == b':')
                .filter(|p| !p.is_empty() && !inside(p))
                .collect();
            if kept.is_empty() {
                out.push((k.clone(), None));
            } else {
                out.push((k.clone(), Some(OsStr::from_bytes(&kept.join(&b':')).to_owned())));
            }
        } else {
            out.push((k.clone(), None));
        }
    }
    out
}

/// Give `cmd` the environment without the AppImage's, keeping what `cmd`
/// sets itself.
pub(super) fn clean(cmd: &mut Command) {
    let vars: Vec<(OsString, OsString)> = std::env::vars_os().collect();
    let own: Vec<OsString> = cmd.get_envs().map(|(k, _)| k.to_os_string()).collect();
    for (k, v) in changes(&vars) {
        if own.contains(&k) {
            continue;
        }
        match v {
            Some(v) => cmd.env(k, v),
            None => cmd.env_remove(k),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(pairs: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
        pairs.iter().map(|(k, v)| (k.into(), v.into())).collect()
    }

    fn get<'a>(c: &'a [(OsString, Option<OsString>)], k: &str) -> Option<&'a Option<OsString>> {
        c.iter().find(|(n, _)| n == k).map(|(_, v)| v)
    }

    #[test]
    fn the_appimage_s_variables_go_and_the_user_s_stay() {
        let app = "/tmp/.mount_romforABC";
        let c = changes(&vars(&[
            ("APPDIR", app),
            ("SHARUN_DIR", app),
            ("APPIMAGE", "/home/deck/Applications/romforge.AppImage"),
            (
                "PATH",
                &format!("{app}/bin:{app}/bin:/usr/bin:/home/deck/.local/bin"),
            ),
            (
                "XDG_DATA_DIRS",
                &format!("{app}/share:/usr/local/share:/usr/share"),
            ),
            ("LIBGL_DRIVERS_PATH", &format!("{app}/lib/dri")),
            ("VK_DRIVER_FILES", &format!("{app}/share/vulkan/icd.d")),
            ("GBM_BACKENDS_PATH", &format!("{app}/lib/gbm:/usr/lib/gbm")),
            ("GTK_EXE_PREFIX", app),
            ("HOME", "/home/deck"),
            ("SteamGameId", "123"),
            (
                "LD_PRELOAD",
                "/home/deck/.steam/ubuntu12_64/gameoverlayrenderer.so",
            ),
            ("TZDIR", "/usr/share/zoneinfo"),
        ]));
        assert_eq!(
            get(&c, "PATH"),
            Some(&Some("/usr/bin:/home/deck/.local/bin".into()))
        );
        assert_eq!(
            get(&c, "XDG_DATA_DIRS"),
            Some(&Some("/usr/local/share:/usr/share".into()))
        );
        for gone in [
            "APPDIR",
            "SHARUN_DIR",
            "APPIMAGE",
            "LIBGL_DRIVERS_PATH",
            "VK_DRIVER_FILES",
            "GBM_BACKENDS_PATH",
            "GTK_EXE_PREFIX",
        ] {
            assert_eq!(get(&c, gone), Some(&None), "{gone}");
        }
        for kept in ["HOME", "SteamGameId", "LD_PRELOAD", "TZDIR"] {
            assert_eq!(get(&c, kept), None, "{kept}");
        }
    }

    #[test]
    fn nothing_changes_outside_an_appimage() {
        assert!(changes(&vars(&[("PATH", "/usr/bin"), ("APPDIR", "")])).is_empty());
        assert!(changes(&vars(&[("PATH", "/usr/bin")])).is_empty());
    }

    #[test]
    fn a_list_only_of_appimage_folders_goes() {
        let c = changes(&vars(&[("APPDIR", "/a"), ("XDG_DATA_DIRS", "/a/share")]));
        assert_eq!(get(&c, "XDG_DATA_DIRS"), Some(&None));
        // A folder that only starts with the same letters stays.
        let c = changes(&vars(&[
            ("APPDIR", "/a"),
            ("PATH", "/a/bin:/ab/bin"),
            ("HOME", "/ab"),
        ]));
        assert_eq!(get(&c, "PATH"), Some(&Some("/ab/bin".into())));
        assert_eq!(get(&c, "HOME"), None);
    }

    #[test]
    fn what_the_command_sets_itself_is_kept() {
        let mut cmd = Command::new("true");
        cmd.env("XDG_DATA_DIRS", "/mine");
        clean(&mut cmd);
        assert!(
            cmd.get_envs()
                .any(|(k, v)| k == "XDG_DATA_DIRS" && v == Some(OsStr::new("/mine")))
        );
    }
}
