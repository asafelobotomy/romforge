//! Updates for the emulators romforge installs. An official AppImage in
//! `Emulators/` is behind when the latest release's (`versions.rs`: its
//! file name and size) isn't there; getting it is the download again, the
//! older one kept in `Emulators/old/`. A Flatpak is behind when
//! `flatpak remote-ls --updates` lists it, in your own installation or the
//! system's, and `flatpak update` brings it up to date there. RetroArch's
//! cores have their own (`cores.rs`). An emulator from your distribution,
//! or a program you set, is your package manager's and yours.

use std::path::{Path, PathBuf};

use super::appimage::{is_current, official_images};
use super::flathub::{flatpak_tool, run};
use super::{InstallKind, Versions};
use crate::Error;
use crate::home::Home;
use crate::launch::{self, Env, KnownEmulator};

/// An installed emulator with a newer release to get.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Update {
    /// The emulator's name (`emulator list`).
    pub name: String,
    pub label: String,
    /// `Appimage` or `Flatpak`.
    pub kind: InstallKind,
    /// The release to get, where it is known.
    pub latest: Option<String>,
    /// A Flatpak in the system's installation, not your own.
    pub system: bool,
}

/// Every installed emulator that has an update, by label. Asks Flatpak
/// (which looks at its remotes: the network); `versions` as last fetched.
pub fn updates(env: &Env, home: Option<&Home>, versions: &Versions) -> Vec<Update> {
    let listed = flatpak_tool(env).map_or_else(Vec::new, |f| {
        let mut all = listed(&f, false);
        all.extend(listed(&f, true));
        all
    });
    let dir = home.map(Home::emulators);
    let mut out: Vec<Update> = crate::emusettings::with_settings()
        .filter_map(|e| appimage_update(dir.as_deref(), e, versions).or_else(|| flatpak_update(e, &listed)))
        .collect();
    out.sort_by_key(|u| u.label.to_ascii_lowercase());
    out
}

/// `e`'s official AppImage is in `dir`, and the latest release's isn't.
fn appimage_update(dir: Option<&Path>, e: &KnownEmulator, versions: &Versions) -> Option<Update> {
    let (_, suffix) = e.official_appimage?;
    let r = versions.releases.get(e.name)?;
    let asset = r.asset.as_deref()?;
    let dir = dir?;
    if official_images(dir, e, suffix).is_empty() || is_current(&dir.join(asset), r.size) {
        return None;
    }
    Some(Update {
        name: e.name.to_owned(),
        label: e.label.to_owned(),
        kind: InstallKind::Appimage,
        latest: Some(r.version.clone()),
        system: false,
    })
}

/// A Flatpak with an update: its id, the version to get, and whether it
/// is in the system's installation.
type Listed = (String, Option<String>, bool);

fn flatpak_update(e: &KnownEmulator, listed: &[Listed]) -> Option<Update> {
    let id = e.flatpak.filter(|id| !id.is_empty())?;
    let (_, version, system) = listed.iter().find(|l| l.0 == id)?;
    Some(Update {
        name: e.name.to_owned(),
        label: e.label.to_owned(),
        kind: InstallKind::Flatpak,
        latest: version.clone(),
        system: *system,
    })
}

/// The apps of one installation that have updates; none when Flatpak
/// can't say (no network).
fn listed(flatpak: &Path, system: bool) -> Vec<Listed> {
    let out = crate::host::wrap(std::process::Command::new(flatpak))
        .args(["remote-ls", "--updates", "--app", "--columns=application,version"])
        .arg(if system { "--system" } else { "--user" })
        .stdin(std::process::Stdio::null())
        .output();
    match out {
        Ok(o) if o.status.success() => parse(&String::from_utf8_lossy(&o.stdout), system),
        _ => Vec::new(),
    }
}

/// `remote-ls`'s lines: an id, then its version when it gives one.
fn parse(text: &str, system: bool) -> Vec<Listed> {
    text.lines()
        .filter_map(|l| {
            let mut words = l.split_whitespace();
            let id = words.next().filter(|id| id.contains('.'))?;
            Some((id.to_owned(), words.next().map(str::to_owned), system))
        })
        .collect()
}

/// Bring emulator `name` up to date: its official AppImage when one is in
/// `Emulators/`, else its Flatpak, where it is installed. Returns what
/// was done, for the user.
pub fn update(env: &Env, home: Option<&Home>, name: &str, scan: bool) -> Result<String, Error> {
    let e = launch::known(name).ok_or_else(|| Error::Install(format!("no emulator named {name:?}")))?;
    if let (Some(home), Some((_, suffix))) = (home, e.official_appimage)
        && !official_images(&home.emulators(), e, suffix).is_empty()
    {
        let at: PathBuf = super::install_appimage(home, name, scan)?;
        return Ok(format!("{} is now {}", e.label, at.display()));
    }
    let id = e
        .flatpak
        .filter(|id| !id.is_empty())
        .ok_or_else(|| Error::Install(format!("{} isn't one romforge installed", e.label)))?;
    let flatpak =
        flatpak_tool(env).ok_or_else(|| Error::Install("Flatpak isn't installed on this computer".into()))?;
    // Where it is: your own installation first.
    let system = run(&flatpak, &["info", "--user", id]).is_err();
    let which = if system { "--system" } else { "--user" };
    run(&flatpak, &["update", which, "--noninteractive", "-y", id])?;
    Ok(format!("{} ({id}) is up to date", e.label))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::obtain::Release;

    fn versions(asset: &str, size: u64) -> Versions {
        let mut v = Versions::default();
        v.releases.insert(
            "rpcs3".into(),
            Release {
                version: "v0.0.39".into(),
                date: None,
                from: "GitHub".into(),
                asset: Some(asset.into()),
                size: Some(size),
            },
        );
        v
    }

    #[test]
    fn an_appimage_is_behind_when_the_latest_one_is_not_there() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let e = launch::known("rpcs3").unwrap();
        let new = "rpcs3-v0.0.39-2_linux64.AppImage";
        // None downloaded: nothing to update.
        assert_eq!(appimage_update(Some(dir), e, &versions(new, 3)), None);
        std::fs::write(dir.join("rpcs3-v0.0.38-1_linux64.AppImage"), b"old").unwrap();
        let u = appimage_update(Some(dir), e, &versions(new, 3)).unwrap();
        assert_eq!(
            (u.kind, u.latest.as_deref()),
            (InstallKind::Appimage, Some("v0.0.39"))
        );
        // The latest is there: up to date; the same name at another size
        // (Flycast's never changes) is behind.
        std::fs::write(dir.join(new), b"new").unwrap();
        assert_eq!(appimage_update(Some(dir), e, &versions(new, 3)), None);
        assert!(appimage_update(Some(dir), e, &versions(new, 4)).is_some());
        // A list fetched before romforge kept the file's name says nothing.
        let mut v = versions(new, 4);
        v.releases.get_mut("rpcs3").unwrap().asset = None;
        assert_eq!(appimage_update(Some(dir), e, &v), None);
    }

    #[test]
    fn flatpaks_with_updates_are_read_from_remote_ls() {
        let listed = parse(
            "org.duckstation.DuckStation\tv0.1-9000\nnet.pcsx2.PCSX2\n\norg.other.App\t1.0\n",
            false,
        );
        assert_eq!(listed.len(), 3);
        let u = flatpak_update(launch::known("duckstation").unwrap(), &listed).unwrap();
        assert_eq!(
            (u.kind, u.latest.as_deref(), u.system),
            (InstallKind::Flatpak, Some("v0.1-9000"), false)
        );
        assert_eq!(
            flatpak_update(launch::known("pcsx2").unwrap(), &listed)
                .unwrap()
                .latest,
            None
        );
        assert_eq!(flatpak_update(launch::known("dolphin").unwrap(), &listed), None);
    }
}
