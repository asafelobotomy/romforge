//! Milestone 23: the keys some formats only compress with (Wii partitions
//! in RVZ), read from the user's own files when a game is converted, and
//! held in memory for that only. romforge ships, downloads, links and
//! derives no key, and keeps no key's value or hash; a key is known by its
//! file's name and size, and is right only when the disc it decrypts
//! passes its own hash check ([`crate::rvz::wii`]).
//!
//! The Wii common key is read from:
//! - `common-key.bin` (16 bytes, the name wit and other disc tools use),
//!   anywhere in the RomForge folder's `Bios/`;
//! - BootMii's `keys.bin` (0x400 bytes: a text header, then the console's
//!   OTP from 0x100, the common key at its 0x14), in `Bios/` or where
//!   Dolphin keeps the one it imports with a NAND backup (`Wii/keys.bin`
//!   in its data folder, also the Flatpak's).

use std::path::{Path, PathBuf};

use crate::home::Home;
use crate::launch::existing::UserDirs;
use crate::rvz::wii::Keys;

const COMMON_KEY: &str = "common-key.bin";
const BOOTMII_KEYS: &str = "keys.bin";
const BOOTMII_LEN: usize = 0x400;
const BOOTMII_COMMON_AT: usize = 0x114;
/// Dolphin's folder in the data folder, and its Flatpak.
const DOLPHIN_WII: &str = "dolphin-emu/Wii";
const DOLPHIN_FLATPAK: &str = ".var/app/org.DolphinEmu.dolphin-emu/data";

/// The Wii common key in `bytes`, a file called `name`, if it is one.
fn common_in(name: &str, bytes: &[u8]) -> Option<[u8; 16]> {
    let key: [u8; 16] = if name.eq_ignore_ascii_case(COMMON_KEY) {
        bytes.try_into().ok()?
    } else if name.eq_ignore_ascii_case(BOOTMII_KEYS) && bytes.len() == BOOTMII_LEN {
        bytes[BOOTMII_COMMON_AT..BOOTMII_COMMON_AT + 16].try_into().ok()?
    } else {
        return None;
    };
    (key != [0; 16]).then_some(key)
}

/// Where to look: files under `bios` (a few folders deep), then Dolphin's.
fn candidates(bios: Option<&Path>, user: Option<&UserDirs>) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = bios
        .into_iter()
        .flat_map(|b| walkdir::WalkDir::new(b).max_depth(4).follow_links(false))
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
        .map(walkdir::DirEntry::into_path)
        .collect();
    if let Some(u) = user {
        for base in [u.xdg.data.clone(), u.home.join(DOLPHIN_FLATPAK)] {
            out.push(base.join(DOLPHIN_WII).join(BOOTMII_KEYS));
        }
    }
    out
}

fn wii_from(paths: &[PathBuf]) -> Keys {
    let common = paths.iter().find_map(|p| {
        let name = p.file_name()?.to_str()?;
        if !name.eq_ignore_ascii_case(COMMON_KEY) && !name.eq_ignore_ascii_case(BOOTMII_KEYS) {
            return None;
        }
        // Small files only: nothing big is read for a name that fits.
        if std::fs::metadata(p).ok()?.len() > BOOTMII_LEN as u64 {
            return None;
        }
        common_in(name, &std::fs::read(p).ok()?)
    });
    Keys { common, korean: None }
}

/// The Wii keys the user has, for converting Wii discs to RVZ.
pub fn wii(home: Option<&Home>) -> Keys {
    wii_in(home.map(Home::bios).as_deref())
}

/// The same, from the `Bios/` folder given.
pub fn wii_in(bios: Option<&Path>) -> Keys {
    wii_from(&candidates(bios, UserDirs::detect().as_ref()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_common_key_from_its_own_file_or_bootmii() {
        let t = tempfile::tempdir().unwrap();
        let bios = t.path().join("Bios");
        std::fs::create_dir_all(bios.join("dolphin")).unwrap();
        // Nothing yet; a file of the wrong size is no key.
        std::fs::write(bios.join("dolphin/common-key.bin"), [1u8; 15]).unwrap();
        assert!(wii_from(&candidates(Some(&bios), None)).common.is_none());
        let mut boot = vec![0u8; BOOTMII_LEN];
        boot[BOOTMII_COMMON_AT..BOOTMII_COMMON_AT + 16].copy_from_slice(b"a made-up key!!!");
        std::fs::write(bios.join("keys.bin"), &boot).unwrap();
        assert_eq!(
            wii_from(&candidates(Some(&bios), None)).common,
            Some(*b"a made-up key!!!")
        );
        std::fs::write(bios.join("dolphin/common-key.bin"), b"another made up!").unwrap();
        std::fs::remove_file(bios.join("keys.bin")).unwrap();
        assert_eq!(
            wii_from(&candidates(Some(&bios), None)).common,
            Some(*b"another made up!")
        );
        // Dolphin's own, from a NAND backup.
        let home = t.path().join("u");
        let user = UserDirs {
            xdg: crate::launch::existing::Xdg::detect(&home),
            home: home.clone(),
        };
        let dolphin = user.xdg.data.join(DOLPHIN_WII);
        std::fs::create_dir_all(&dolphin).unwrap();
        std::fs::write(dolphin.join("keys.bin"), &boot).unwrap();
        assert_eq!(
            wii_from(&candidates(None, Some(&user))).common,
            Some(*b"a made-up key!!!")
        );
    }
}
