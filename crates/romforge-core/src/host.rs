//! romforge inside a Flatpak. The emulators, Flatpak itself, the antivirus
//! and uQ's tools are on the host, so they are found through the host's
//! system folders (mounted read-only at [`ROOT`] by `--filesystem=host-os`)
//! and started on the host through `flatpak-spawn --host`. Outside a
//! Flatpak every function here leaves things as they are.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

mod appimage;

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
    use crate::layout::{XDG_CACHE, XDG_CONFIG, XDG_DATA, XDG_STATE};
    for crate::layout::XdgBase { var, under_home } in [XDG_CONFIG, XDG_DATA, XDG_CACHE, XDG_STATE] {
        let host = std::env::var_os(format!("HOST_{var}"))
            .filter(|v| Path::new(v).is_absolute())
            .unwrap_or_else(|| home.join(under_home).into_os_string());
        // SAFETY: called at start-up, before romforge starts any thread.
        unsafe { std::env::set_var(var, host) };
    }
}

/// The folders to look for programs in: `$PATH` outside a Flatpak; inside,
/// the host's usual ones as seen under [`ROOT`] (`/usr/games` too, where
/// Debian and Ubuntu put MAME, ScummVM and Mednafen), and `~/.local/bin`.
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
        ["/usr/local/bin", "/usr/bin", "/bin", "/usr/games"]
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

/// `var` as a program romforge starts inherits it: without the AppImage's.
pub(crate) fn child_var(var: &str) -> Option<String> {
    let vars: Vec<_> = std::env::vars_os().collect();
    let changed = appimage::changes(&vars).into_iter().find(|(k, _)| k == var);
    let value = match changed {
        Some((_, v)) => v,
        None => std::env::var_os(var),
    };
    value.and_then(|v| v.into_string().ok())
}

/// `cmd` made to run on the host when romforge is in a Flatpak: the same
/// program, arguments, environment and folder, through `flatpak-spawn
/// --host`, with [`ROOT`] taken off every path. Set stdio, then run it.
/// `--watch-bus` ends it when romforge's sandbox goes; signals sent to
/// flatpak-spawn reach it. Arguments added after wrapping still reach the
/// program (as given); environment and folder set after it don't.
/// From romforge's AppImage, the AppImage's own environment is taken out
/// ([`appimage`]).
pub fn wrap(mut cmd: Command) -> Command {
    if !sandboxed() {
        appimage::clean(&mut cmd);
        crate::framegen::give_back(&mut cmd);
        return cmd;
    }
    wrap_for_host(&cmd, None)
}

/// [`wrap`], for a game's emulator. When Steam started romforge (Game
/// Mode on a Steam Deck), the emulator also runs below [`REAPER`] as
/// `reaper SteamLaunch AppId=<id> -- program`: on the host it is a child of
/// `flatpak-session-helper`, not of Steam's game, and gamescope gives a
/// window the focus by the Steam app id it finds in the window's process
/// cgroup or in a `reaper` ancestor with those arguments
/// (`src/Utils/Process.cpp`). Without it Game Mode keeps romforge's own
/// window in front. Outside a Flatpak the emulator is romforge's own
/// child, below Steam's reaper already.
pub fn wrap_game(mut cmd: Command) -> Command {
    if !sandboxed() {
        appimage::clean(&mut cmd);
        crate::framegen::give_back(&mut cmd);
        return cmd;
    }
    let steam = steam_app_id().zip(reaper_on_host());
    wrap_for_host(&cmd, steam.as_ref().map(|(id, r)| (*id, r.as_path())))
}

/// The Steam app id of what Steam started romforge as, from the variables
/// Steam sets for a game: `SteamGameId` (for a non-Steam shortcut the 64-bit
/// game id, the app id in its upper half), else `SteamAppId`.
pub fn steam_app_id() -> Option<u32> {
    steam_app_id_from(|k| std::env::var(k).ok())
}

fn steam_app_id_from(var: impl Fn(&str) -> Option<String>) -> Option<u32> {
    ["SteamGameId", "SteamOverlayGameId", "SteamAppId"]
        .into_iter()
        .filter_map(|k| var(k)?.trim().parse::<u64>().ok())
        .map(|n| if n > u64::from(u32::MAX) { n >> 32 } else { n })
        .find(|&n| n != 0)
        .and_then(|n| u32::try_from(n).ok())
}

/// romforge's stand-in for Steam's `reaper`, in the Flatpak
/// (packaging/flatpak/io.github.asafelobotomy.romforge.yml): a shell
/// script by that name, so the kernel names its process `reaper`, which
/// starts the program after `--` and passes on the signals it gets.
pub const REAPER: &str = "/app/libexec/romforge/reaper";

/// [`REAPER`] as the host names it: under the Flatpak's `app-path`
/// (`/.flatpak-info`).
fn reaper_on_host() -> Option<PathBuf> {
    if !Path::new(REAPER).is_file() {
        return None;
    }
    let info = std::fs::read_to_string("/.flatpak-info").ok()?;
    let rest = Path::new(REAPER).strip_prefix("/app").ok()?;
    Some(app_path(&info)?.join(rest))
}

/// `app-path` in `/.flatpak-info`'s `[Instance]`.
fn app_path(info: &str) -> Option<PathBuf> {
    let mut section = "";
    for line in info.lines().map(str::trim) {
        if line.starts_with('[') {
            section = line;
        } else if section == "[Instance]"
            && let Some(v) = line.strip_prefix("app-path=")
            && Path::new(v.trim()).is_absolute()
        {
            return Some(PathBuf::from(v.trim()));
        }
    }
    None
}

fn host_arg(a: &std::ffi::OsStr) -> OsString {
    let p = Path::new(a);
    if p.starts_with(ROOT) {
        on_host(p).into_os_string()
    } else {
        a.to_os_string()
    }
}

/// `steam`: the Steam app id and the host's [`REAPER`] to start it below.
fn wrap_for_host(cmd: &Command, steam: Option<(u32, &Path)>) -> Command {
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
    if let Some((id, reaper)) = steam {
        out.arg(reaper)
            .args(["SteamLaunch", &format!("AppId={id}"), "--"]);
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
        let w = wrap_for_host(&c, None);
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
    fn a_game_started_from_steam_goes_below_the_reaper() {
        let mut c = Command::new("/run/host/usr/bin/mgba-qt");
        c.arg("/home/deck/Game.gba");
        let reaper = Path::new("/var/lib/flatpak/app/x/files/libexec/romforge/reaper");
        let w = wrap_for_host(&c, Some((3_123_456_789, reaper)));
        assert_eq!(
            args(&w)[3..],
            [
                "/var/lib/flatpak/app/x/files/libexec/romforge/reaper",
                "SteamLaunch",
                "AppId=3123456789",
                "--",
                "/usr/bin/mgba-qt",
                "/home/deck/Game.gba",
            ]
        );
    }

    #[test]
    fn the_steam_app_id_comes_from_steams_variables() {
        let id = |pairs: &[(&str, String)]| {
            steam_app_id_from(|k| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.clone()))
        };
        // A non-Steam shortcut: SteamAppId=0, the app id in the game id's upper half.
        let game = ((3_123_456_789u64 << 32) | 0x0200_0000).to_string();
        assert_eq!(
            id(&[("SteamAppId", "0".into()), ("SteamGameId", game)]),
            Some(3_123_456_789)
        );
        // A Steam game.
        assert_eq!(id(&[("SteamGameId", "1245620".into())]), Some(1_245_620));
        assert_eq!(id(&[("SteamAppId", "0".into())]), None);
        assert_eq!(id(&[("SteamGameId", "x".into())]), None);
        assert_eq!(id(&[]), None);
    }

    #[test]
    fn the_app_path_is_read_from_the_instance_section() {
        let info = "[Application]\nname=io.github.asafelobotomy.romforge\n\n[Instance]\ninstance-id=1\n\
                    app-path=/var/lib/flatpak/app/io.github.asafelobotomy.romforge/x86_64/stable/abc/files\n";
        assert_eq!(
            app_path(info),
            Some(PathBuf::from(
                "/var/lib/flatpak/app/io.github.asafelobotomy.romforge/x86_64/stable/abc/files"
            ))
        );
        assert_eq!(app_path("[Application]\napp-path=/x\n"), None);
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
