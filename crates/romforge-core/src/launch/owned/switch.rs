//! Milestone 22: the Switch emulators, from romforge's own config. Read in
//! their source on 2026-12-17 (Eden v0.2.1, Citron 2026-04-27, yuzu
//! mainline-0-1734, Ryubing 1.4.0 and Ryujinx's last master):
//!
//! - The yuzu line keeps its data in `$XDG_DATA_HOME/<name>` (keys in
//!   `keys/`, the console's NAND in `nand/`, its SD card in `sdmc/`), its
//!   config in `$XDG_CONFIG_HOME/<name>/qt-config.ini` (Qt's INI: a key
//!   counts only with `key\default=false` beside it) and its caches in
//!   `$XDG_CACHE_HOME/<name>` (`common/fs/path_util.cpp`). There is no
//!   flag for the data folder, so romforge sets the three. The NAND and SD
//!   card are yours (that emulator's, or an older one of the line's) when
//!   you have them, set by `[Data Storage]`, else romforge's in `Saves/`;
//!   firmware from the BIOS page is linked only into a NAND of romforge's.
//! - Ryujinx (and Ryubing) keeps everything in the folder `-r` names (the
//!   table's `config` flag), which must exist: keys in `system/`, the NAND
//!   in `bis/` (firmware as `registered/<id>.nca/00`), with no key to move
//!   the NAND; romforge's `bis/user` (the saves) is a link to `Saves/`.

use std::path::{Path, PathBuf};

use super::existing::UserDirs;
use super::theirs::{first, moved_in, usual};
use super::{ConfigWrite, Format, Prepare};
use crate::layout::{XDG_CACHE, XDG_CONFIG, XDG_DATA};

/// One of the yuzu line: its folder name, the folders of its own and older
/// lines whose NAND it reads (never a newer one's), their Flatpaks, and
/// the `[UI]` keys that would ask something on start.
struct Kind {
    name: &'static str,
    reads: &'static [&'static str],
    quiet: &'static [(&'static str, &'static str)],
}

/// Asked on start by all three (`uisettings.h`): "stop the game?" (2:
/// never), yuzu's telemetry notice (`calloutFlags` 1: seen).
const QUIET: &[(&str, &str)] = &[("[UI]confirmStop", "2"), ("[UI]calloutFlags", "1")];

const KINDS: &[Kind] = &[
    Kind {
        name: "eden",
        reads: &["eden", "citron", "yuzu"],
        // Its update check (off in its own builds), and "Wayland detected".
        quiet: &[
            ("[UI]check_for_updates", "false"),
            ("[UI]gui_hide_backend_warning", "true"),
        ],
    },
    Kind {
        name: "citron",
        reads: &["citron", "yuzu"],
        quiet: &[("[UI]check_for_updates_on_start", "false")],
    },
    Kind {
        name: "yuzu",
        reads: &["yuzu"],
        quiet: &[],
    },
];

/// Their Flatpaks (`launch/table.rs`): Eden's on Flathub; yuzu's, taken
/// down, where it was installed.
const FLATPAKS: &[&str] = &["dev.eden_emu.eden", "org.yuzu_emu.yuzu"];

/// `name`'s folder, when it is one of the yuzu line.
pub(crate) fn yuzu_line(name: &str) -> bool {
    KINDS.iter().any(|k| k.name == name)
}

/// Where each Switch emulator finds your key files, under its `Bios/`
/// folder, as the launch below links them in: the yuzu line's `keys/`,
/// Ryujinx's `system/`.
pub(crate) fn keys_dir(name: &str) -> Option<&'static str> {
    match name {
        "ryujinx" => Some("system"),
        n if yuzu_line(n) => Some("keys"),
        _ => None,
    }
}

/// Where each finds the firmware's NCAs, under its `Bios/` folder: the
/// NAND's `registered/` (each NCA a plain file; in Ryujinx a folder holding
/// it as `00`, `firmware_file`).
pub(crate) fn firmware_dir(name: &str) -> Option<&'static str> {
    match name {
        "ryujinx" => Some(RYUJINX_REGISTERED),
        n if yuzu_line(n) => Some("nand/system/Contents/registered"),
        _ => None,
    }
}

/// The folder holding your `prod.keys` in `bios` (the RomForge folder's
/// `Bios/`): the first Switch emulator's, in the table's order, that has
/// one.
pub(crate) fn keys_in(bios: &Path) -> Option<PathBuf> {
    ["eden", "citron", "yuzu", "ryujinx"]
        .iter()
        .filter_map(|e| Some(bios.join(e).join(keys_dir(e)?)))
        .find(|d| d.join("prod.keys").is_file())
}

const RYUJINX_REGISTERED: &str = "bis/system/Contents/registered";

/// Where the firmware NCA `name` goes in the `registered/` folder `dir`.
pub(crate) fn firmware_file(dir: &Path, name: &str) -> PathBuf {
    if dir.ends_with(RYUJINX_REGISTERED) {
        dir.join(name).join("00")
    } else {
        dir.join(name)
    }
}

/// The folder holding your `nand/` for one of the line: the first of
/// `reads`, in XDG or a Flatpak.
pub fn yuzu_storage(user: &UserDirs, reads: &[&str]) -> Option<PathBuf> {
    reads.iter().find_map(|d| {
        FLATPAKS
            .iter()
            .find_map(|id| first(usual(user, id, true, d)).filter(|f| f.join("nand").is_dir()))
    })
}

/// The qt-config.ini of `name`, relative to its romforge folder.
pub(crate) fn qt_config(name: &str) -> String {
    format!("{name}/{}", super::files::CITRA_QT)
}

/// Eden, Citron or yuzu (`name`).
pub(super) fn yuzu(
    name: &str,
    dir: &Path,
    bios: &Path,
    saves: &Path,
    user: Option<&UserDirs>,
) -> Option<Prepare> {
    let kind = KINDS.iter().find(|k| k.name == name)?;
    let s = |p: &Path| p.to_string_lossy().into_owned();
    let (data, cache) = (dir.join("data"), dir.join("cache"));
    let mut p = Prepare {
        dirs: vec![
            dir.to_path_buf(),
            bios.to_path_buf(),
            data.join(name),
            cache.clone(),
        ],
        env: vec![
            (XDG_CONFIG.var.into(), s(dir)),
            (XDG_DATA.var.into(), s(&data)),
            (XDG_CACHE.var.into(), s(&cache)),
        ],
        ..Prepare::default()
    };
    let theirs = user
        .filter(|_| !moved_in(dir))
        .and_then(|u| yuzu_storage(u, kind.reads));
    // The BIOS page's firmware goes only into a NAND of romforge's.
    if theirs.is_none() {
        p.links.push((bios.join("nand"), saves.join("nand")));
    }
    let storage = theirs.unwrap_or_else(|| saves.to_path_buf());
    p.links.push((bios.join("keys"), data.join(name).join("keys")));
    let folder = |d: &str| s(&storage.join(d));
    let mut keys: Vec<(String, String)> = QUIET
        .iter()
        .chain(kind.quiet)
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    // Read with no default (`config.cpp`): the folders must exist, or the
    // emulator keeps its own.
    keys.extend([
        ("[Data%20Storage]nand_directory".to_owned(), folder("nand")),
        ("[Data%20Storage]sdmc_directory".to_owned(), folder("sdmc")),
    ]);
    p.dirs.extend([storage.join("nand"), storage.join("sdmc")]);
    p.writes.push(ConfigWrite {
        path: dir.join(qt_config(name)),
        format: Format::QtIni,
        keys,
        remove: Vec::new(),
    });
    Some(p)
}

/// Ryujinx: its folder is `dir` itself (`-r`), keys and firmware linked
/// in from `Bios/ryujinx/` (`system/`, `bis/`), its saves (`bis/user`) a
/// folder of `Saves/`.
pub(super) fn ryujinx(dir: &Path, bios: &Path, saves: &Path) -> Prepare {
    Prepare {
        dirs: vec![
            dir.to_path_buf(),
            bios.to_path_buf(),
            dir.join("bis"),
            saves.to_path_buf(),
        ],
        links: vec![(bios.to_path_buf(), dir.to_path_buf())],
        folder_links: vec![(saves.join("Ryujinx"), dir.join("bis/user"))],
        ..Prepare::default()
    }
}

#[cfg(test)]
mod tests {
    use super::super::existing::Xdg;
    use super::super::prepare;
    use super::*;

    fn user(home: &Path) -> UserDirs {
        UserDirs {
            home: home.to_path_buf(),
            xdg: Xdg {
                config: home.join(".config"),
                data: home.join(".local/share"),
            },
        }
    }

    #[test]
    fn eden_runs_from_romforge_s_folders_with_its_keys_linked_in() {
        let t = tempfile::tempdir().unwrap();
        let (dir, bios, saves) = (
            t.path().join("eden"),
            t.path().join("Bios/eden"),
            t.path().join("Saves/Switch"),
        );
        std::fs::create_dir_all(bios.join("keys")).unwrap();
        std::fs::write(bios.join("keys/prod.keys"), "header_key = 00").unwrap();
        let fw = bios.join("nand/system/Contents/registered");
        std::fs::create_dir_all(&fw).unwrap();
        std::fs::write(fw.join("0123456789abcdef0123456789abcdef.nca"), "n").unwrap();
        let p = yuzu("eden", &dir, &bios, &saves, None).unwrap();
        prepare(&p).unwrap();
        let ini = std::fs::read_to_string(dir.join("eden/qt-config.ini")).unwrap();
        for want in [
            "confirmStop = 2",
            "confirmStop\\default = false",
            "check_for_updates = false",
            &format!("nand_directory = {}", saves.join("nand").display()),
        ] {
            assert!(ini.contains(want), "{want} in {ini}");
        }
        assert!(ini.contains("[Data%20Storage]"), "{ini}");
        assert_eq!(
            std::fs::read_to_string(dir.join("data/eden/keys/prod.keys")).unwrap(),
            "header_key = 00"
        );
        assert!(
            saves
                .join("nand/system/Contents/registered/0123456789abcdef0123456789abcdef.nca")
                .exists()
        );
        assert!(
            p.env
                .iter()
                .any(|(k, v)| k == "XDG_DATA_HOME" && v.ends_with("eden/data"))
        );
    }

    #[test]
    fn your_own_nand_is_used_where_it_is_and_gets_no_firmware_of_ours() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("home");
        let theirs = home.join(".local/share/yuzu");
        std::fs::create_dir_all(theirs.join("nand")).unwrap();
        let (dir, bios, saves) = (
            t.path().join("citron"),
            t.path().join("Bios/citron"),
            t.path().join("Saves/Switch"),
        );
        std::fs::create_dir_all(bios.join("nand/system")).unwrap();
        std::fs::write(bios.join("nand/system/x.nca"), "n").unwrap();
        let p = yuzu("citron", &dir, &bios, &saves, Some(&user(&home))).unwrap();
        prepare(&p).unwrap();
        let ini = std::fs::read_to_string(dir.join("citron/qt-config.ini")).unwrap();
        assert!(
            ini.contains(&format!("nand_directory = {}", theirs.join("nand").display())),
            "{ini}"
        );
        assert!(
            !theirs.join("nand/system/x.nca").exists(),
            "nothing linked into yours"
        );
        // Eden doesn't read a newer line's: Citron doesn't read Eden's.
        assert!(yuzu("yuzu", &dir, &bios, &saves, None).is_some());
    }

    #[test]
    fn ryujinx_finds_keys_and_firmware_in_its_folder_and_saves_in_saves() {
        let t = tempfile::tempdir().unwrap();
        let (dir, bios, saves) = (
            t.path().join("ryujinx"),
            t.path().join("Bios/ryujinx"),
            t.path().join("Saves/Switch"),
        );
        let fw = bios.join("bis/system/Contents/registered/0123456789abcdef0123456789abcdef.nca");
        std::fs::create_dir_all(&fw).unwrap();
        std::fs::write(fw.join("00"), "n").unwrap();
        std::fs::create_dir_all(bios.join("system")).unwrap();
        std::fs::write(bios.join("system/prod.keys"), "k").unwrap();
        prepare(&ryujinx(&dir, &bios, &saves)).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join("system/prod.keys")).unwrap(),
            "k"
        );
        assert!(
            dir.join("bis/system/Contents/registered/0123456789abcdef0123456789abcdef.nca/00")
                .exists()
        );
        std::fs::write(dir.join("bis/user/x"), "s").unwrap();
        assert!(saves.join("Ryujinx/x").exists(), "saves land in Saves/");
    }
}
