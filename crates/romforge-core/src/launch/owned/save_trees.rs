//! Milestone 27, stage 1: the emulators whose saves can't be pointed at
//! `Saves/` and stay inside a data tree, and where in it each game's save
//! folder is, so a backup copy of each can be kept (`saves::backup`). The
//! trees are the ones romforge's config points each at (as in
//! `gamedata.rs` and `azahar.rs`): yours where it is, or RomForge's once
//! moved in, else the emulator's default inside romforge's config.
//!
//! - RPCS3: `dev_hdd0/home/00000001/savedata/<title ID…>/`.
//! - Cemu: `<mlc>/usr/save/<high>/<low>/` (the title ID's halves).
//! - Azahar, Lime3DS, Citra: `sdmc/Nintendo 3DS/<id0>/<id1>/title/<high>/
//!   <low>/data/`; none while the SD card is romforge's, in `Saves/`.
//! - Dolphin's Wii NAND: `Wii/title/<high>/<low>/data/`.
//!
//! xemu's saves are inside its hard disk image: [`xemu_hdd`] is where that
//! image is (`saves::backup` reads it).

use std::path::{Path, PathBuf};

use super::existing::UserDirs;
use super::theirs::{cemu_mlc, citra_storage, moved_in, rpcs3_devices, xemu_file};
use crate::home::Home;
use crate::systems::key;

/// A data tree: its system, its root, and where its save folders are below
/// it (`*` any one folder).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveTree {
    pub system: &'static str,
    pub root: PathBuf,
    pub pattern: &'static [&'static str],
}

/// `name`'s data tree, if it keeps saves outside `Saves/`.
pub fn save_tree(name: &str, home: &Home, user: Option<&UserDirs>) -> Option<SaveTree> {
    let dir = home.emulator_config(name);
    let (system, root, pattern): (_, PathBuf, &'static [&'static str]) = match name {
        "rpcs3" => {
            let hdd = if moved_in(&dir) {
                None
            } else {
                user.map(rpcs3_devices)
                    .and_then(|d| d.into_iter().find(|(dev, _)| *dev == "dev_hdd0"))
                    .map(|(_, p)| p)
            };
            let hdd = hdd.unwrap_or_else(|| dir.join("rpcs3/dev_hdd0"));
            (
                key!("PlayStation 3"),
                hdd.join("home/00000001"),
                &["savedata", "*"],
            )
        }
        "cemu" => {
            let mlc = user.filter(|_| !moved_in(&dir)).and_then(cemu_mlc);
            let mlc = mlc.unwrap_or_else(|| dir.join("data/Cemu/mlc01"));
            (key!("Wii U"), mlc, &["usr", "save", "*", "*"])
        }
        n if super::azahar::folders(n).is_some() => {
            let (_, reads) = super::azahar::folders(n)?;
            let storage = user
                .filter(|_| !moved_in(&dir))
                .and_then(|u| citra_storage(u, reads))?;
            (
                key!("Nintendo 3DS"),
                storage.join("sdmc/Nintendo 3DS"),
                &["*", "*", "title", "*", "*", "data"],
            )
        }
        "dolphin" => (key!("Wii"), dir.join("Wii"), &["title", "*", "*", "data"]),
        _ => return None,
    };
    Some(SaveTree {
        system,
        root,
        pattern,
    })
}

/// xemu's hard disk image, as romforge's config points xemu at it
/// (`gamedata.rs`): yours where your `xemu.toml` says, else RomForge's in
/// `Bios/xemu/` (`None`: neither is there).
pub fn xemu_hdd(home: &Home, user: Option<&UserDirs>) -> Option<PathBuf> {
    let dir = home.emulator_config("xemu");
    user.filter(|_| !moved_in(&dir))
        .and_then(|u| xemu_file(u, "hdd_path"))
        .or_else(|| Some(home.bios().join("xemu").join(super::files::XEMU_HDD)))
        .filter(|p| p.is_file())
}

impl SaveTree {
    /// Each save folder in the tree, as its path below the root.
    pub fn folders(&self) -> Vec<PathBuf> {
        let mut at = vec![PathBuf::new()];
        for part in self.pattern {
            at = at.into_iter().flat_map(|rel| self.children(&rel, part)).collect();
        }
        at.sort();
        at
    }

    fn children(&self, rel: &Path, part: &str) -> Vec<PathBuf> {
        let here = self.root.join(rel);
        if part != "*" {
            return if here.join(part).is_dir() {
                vec![rel.join(part)]
            } else {
                Vec::new()
            };
        }
        std::fs::read_dir(&here)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .map(|e| rel.join(e.file_name()))
            .collect()
    }
}
