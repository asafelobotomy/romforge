//! Milestone 22: the Switch's key files and firmware on the BIOS page.
//! Neither has a hash to match (romforge keeps no key values or hashes,
//! and each firmware version is hundreds of NCAs), so both are recognised
//! by their format: a key file by its lines (`nx::keys::recognise`), the
//! firmware as a folder or zip of NCAs named by their content ID, with
//! its metadata NCAs (`.cnmt.nca`). Each goes where the emulators' launch
//! links it in from (`launch::switch`), whatever path RetroBIOS's list
//! gives, and one firmware version never goes into a folder holding
//! another.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use super::FileReq;
use super::walk::SourceId;
use crate::launch::switch;
use crate::nx::keys::KeyFile;

/// The fewest NCAs a firmware has (every version has a couple of hundred):
/// fewer is a game's loose NCAs, not a firmware.
const FEWEST: usize = 20;

/// Where `emulator` finds `f` under its `Bios/` folder, when it is a key
/// file or the firmware folder of a Switch emulator.
pub(super) fn place(emulator: &str, f: &FileReq) -> Option<PathBuf> {
    if f.directory {
        return switch::firmware_dir(emulator).map(PathBuf::from);
    }
    let key = [KeyFile::Prod, KeyFile::Title]
        .iter()
        .any(|k| f.name.eq_ignore_ascii_case(k.name()));
    key.then(|| switch::keys_dir(emulator))
        .flatten()
        .map(|d| Path::new(d).join(&f.name))
}

/// A folder the emulator needs files in holds some.
pub(super) fn filled(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|mut d| d.next().is_some())
}

/// `<32 hex digits>.nca` or `.cnmt.nca`: an NCA named by its content ID.
pub(super) fn is_nca(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let Some(id) = lower.strip_suffix(".nca") else {
        return false;
    };
    let id = id.strip_suffix(".cnmt").unwrap_or(id);
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Where a dropped file sits: its folder, or its archive and the folder in
/// it.
fn container(id: &SourceId) -> String {
    let shown = id.shown();
    shown.strip_suffix(&id.name()).unwrap_or(&shown).to_owned()
}

/// The firmware in a drop: the NCAs of the first folder (or zip) holding
/// enough of them, with its metadata, by name. Further ones are other
/// versions, never mixed in: they are returned to be named as skipped.
pub(super) fn firmware(ids: &[&SourceId]) -> (HashSet<String>, Vec<String>) {
    let mut by: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for id in ids {
        let name = id.name();
        if is_nca(&name) {
            by.entry(container(id)).or_default().push(name);
        }
    }
    let mut groups = by.into_iter().filter(|(_, names)| {
        names.len() >= FEWEST
            && names
                .iter()
                .any(|n| n.to_ascii_lowercase().ends_with(".cnmt.nca"))
    });
    let first = groups
        .next()
        .map(|(_, n)| n.into_iter().collect())
        .unwrap_or_default();
    (first, groups.map(|(c, _)| c).collect())
}

/// `dir` holds another firmware: an NCA that isn't one of `names`.
pub(super) fn other_version(dir: &Path, names: &HashSet<String>) -> bool {
    std::fs::read_dir(dir).is_ok_and(|d| {
        d.filter_map(Result::ok)
            .any(|e| !names.contains(&e.file_name().to_string_lossy().into_owned()))
    })
}

/// Where firmware NCA `name` goes in the `registered/` folder `dir`.
pub(super) fn firmware_file(dir: &Path, name: &str) -> PathBuf {
    switch::firmware_file(dir, name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(file: &str, members: &[&str]) -> SourceId {
        SourceId {
            file: file.into(),
            members: members.iter().map(|m| (*m).to_owned()).collect(),
        }
    }

    #[test]
    fn ncas_named_by_content_id_are_told_apart() {
        assert!(is_nca("0123456789abcdef0123456789ABCDEF.nca"));
        assert!(is_nca("0123456789abcdef0123456789abcdef.cnmt.nca"));
        assert!(!is_nca("Game.nca") && !is_nca("0123456789abcdef0123456789abcdef.nsp"));
    }

    #[test]
    fn one_firmware_version_is_taken_from_a_drop() {
        let nca = |i: usize, meta: bool| format!("{i:032x}{}.nca", if meta { ".cnmt" } else { "" });
        let mut ids = Vec::new();
        for i in 0..FEWEST {
            ids.push(id("/d/fw.zip", &[&format!("19.0.1/{}", nca(i, i == 0))]));
            ids.push(id(&format!("/d/20.0.0/{}", nca(i + 100, i == 0)), &[]));
        }
        // A game's few loose NCAs are no firmware.
        ids.push(id(&format!("/d/game/{}", nca(500, true)), &[]));
        let refs: Vec<&SourceId> = ids.iter().collect();
        let (names, others) = firmware(&refs);
        assert_eq!(names.len(), FEWEST);
        assert!(names.contains(&nca(100, true)), "{names:?}");
        assert_eq!(others, ["/d/fw.zip › 19.0.1/"]);
    }

    #[test]
    fn key_files_and_firmware_go_where_the_launch_links_them() {
        let prod = FileReq {
            name: "prod.keys".into(),
            path: Some("somewhere/prod.keys".into()),
            ..FileReq::default()
        };
        let fw = FileReq {
            name: "registered/".into(),
            directory: true,
            ..FileReq::default()
        };
        assert_eq!(place("eden", &prod), Some("keys/prod.keys".into()));
        assert_eq!(place("ryujinx", &prod), Some("system/prod.keys".into()));
        assert_eq!(
            place("ryujinx", &fw),
            Some("bis/system/Contents/registered".into())
        );
        assert_eq!(place("azahar", &prod), None);
        let dir = Path::new("/b/ryujinx/bis/system/Contents/registered");
        assert_eq!(firmware_file(dir, "a.nca"), dir.join("a.nca/00"));
    }
}
