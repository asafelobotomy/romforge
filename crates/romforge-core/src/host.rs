//! romforge inside a Flatpak. The emulators, Flatpak itself, the antivirus
//! and uQ's tools are on the host, so they are found through the host's
//! system folders (mounted read-only at [`ROOT`] by `--filesystem=host-os`)
//! and started on the host through `flatpak-spawn --host`. Outside a
//! Flatpak every function here leaves things as they are.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Where the host's `/usr` (and `/bin`, `/lib`) is seen from inside.
pub const ROOT: &str = "/run/host";

/// Whether romforge runs inside a Flatpak.
pub fn sandboxed() -> bool {
    std::env::var_os("FLATPAK_ID").is_some_and(|v| !v.is_empty())
}

/// The host's XDG folders: Flatpak points `$XDG_CONFIG_HOME` and the rest at
/// the app's own folder under `~/.var/app`, and keeps the host's values in
/// `$HOST_XDG_CONFIG_HOME` and so on (unset when the host has the defaults).
/// romforge reads and writes the host's, where the emulators keep theirs and
/// where the AUR package keeps romforge's own, so both installs share one
/// library. Call before any thread starts.
pub fn adopt_host_dirs() {
    if !sandboxed() {
        return;
    }
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return;
    };
    for (var, under_home) in [
        ("XDG_CONFIG_HOME", ".config"),
        ("XDG_DATA_HOME", ".local/share"),
        ("XDG_CACHE_HOME", ".cache"),
        ("XDG_STATE_HOME", ".local/state"),
    ] {
        let host = std::env::var_os(format!("HOST_{var}"))
            .filter(|v| Path::new(v).is_absolute())
            .unwrap_or_else(|| home.join(under_home).into_os_string());
        // SAFETY: called at start-up, before romforge starts any thread.
        unsafe { std::env::set_var(var, host) };
    }
}

/// The folders to look for programs in: `$PATH` outside a Flatpak; inside,
/// the host's usual ones as seen under [`ROOT`], and `~/.local/bin`.
pub fn path_dirs() -> Vec<PathBuf> {
    if !sandboxed() {
        return std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).collect())
            .unwrap_or_default();
    }
    let mut v: Vec<PathBuf> = std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join(".local/bin"))
        .into_iter()
        .collect();
    v.extend(
        ["/usr/local/bin", "/usr/bin", "/bin"]
            .iter()
            .map(|d| seen(Path::new(d))),
    );
    v
}

/// A host system path (`/usr/lib/libretro`) as seen from here.
pub fn seen(path: &Path) -> PathBuf {
    if sandboxed() {
        Path::new(ROOT).join(path.strip_prefix("/").unwrap_or(path))
    } else {
        path.to_path_buf()
    }
}

/// A path as the host names it: [`ROOT`] taken off.
pub fn on_host(path: &Path) -> PathBuf {
    path.strip_prefix(ROOT)
        .map_or_else(|_| path.to_path_buf(), |rest| Path::new("/").join(rest))
}

/// `cmd` made to run on the host when romforge is in a Flatpak: the same
/// program, arguments, environment and folder, through `flatpak-spawn
/// --host`, with [`ROOT`] taken off every path. Set stdio, then run it.
/// `--watch-bus` ends it when romforge's sandbox goes; signals sent to
/// flatpak-spawn reach it. Arguments added after wrapping still reach the
/// program (as given); environment and folder set after it don't.
pub fn wrap(cmd: Command) -> Command {
    if !sandboxed() {
        return cmd;
    }
    wrap_for_host(&cmd)
}

fn host_arg(a: &std::ffi::OsStr) -> OsString {
    let p = Path::new(a);
    if p.starts_with(ROOT) {
        on_host(p).into_os_string()
    } else {
        a.to_os_string()
    }
}

fn wrap_for_host(cmd: &Command) -> Command {
    let mut out = Command::new("flatpak-spawn");
    out.args(["--host", "--watch-bus"]);
    if let Some(dir) = cmd.get_current_dir() {
        let mut a = OsString::from("--directory=");
        a.push(on_host(dir));
        out.arg(a);
    }
    for (k, v) in cmd.get_envs() {
        let mut a = OsString::from(if v.is_some() { "--env=" } else { "--unset-env=" });
        a.push(k);
        if let Some(v) = v {
            a.push("=");
            a.push(host_arg(v));
        }
        out.arg(a);
    }
    out.arg(host_arg(cmd.get_program()));
    out.args(cmd.get_args().map(host_arg));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(c: &Command) -> Vec<String> {
        std::iter::once(c.get_program())
            .chain(c.get_args())
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn a_command_goes_to_the_host_with_its_folder_env_and_paths() {
        let mut c = Command::new("/run/host/usr/bin/retroarch");
        c.args([
            "-L",
            "/run/host/usr/lib/libretro/snes9x_libretro.so",
            "/home/a/Game.sfc",
        ])
        .env("A", "/run/host/usr/share/x")
        .env_remove("B")
        .current_dir("/home/a/RomForge");
        let w = wrap_for_host(&c);
        assert_eq!(
            args(&w),
            [
                "flatpak-spawn",
                "--host",
                "--watch-bus",
                "--directory=/home/a/RomForge",
                "--env=A=/usr/share/x",
                "--unset-env=B",
                "/usr/bin/retroarch",
                "-L",
                "/usr/lib/libretro/snes9x_libretro.so",
                "/home/a/Game.sfc",
            ]
        );
    }

    #[test]
    fn host_paths_lose_the_mount_point_only() {
        assert_eq!(
            on_host(Path::new("/run/host/usr/bin/mame")),
            Path::new("/usr/bin/mame")
        );
        assert_eq!(on_host(Path::new("/run/hostile/x")), Path::new("/run/hostile/x"));
        assert_eq!(on_host(Path::new("/home/a/x")), Path::new("/home/a/x"));
    }
}
