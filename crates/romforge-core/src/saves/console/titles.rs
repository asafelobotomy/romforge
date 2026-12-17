//! 3DS and Wii U saves, which their emulators keep in folders named by
//! title ID (Azahar's SD card: `<id0>/<id1>/title/<high>/<low>/data/`;
//! Cemu's mlc: `usr/save/<high>/<low>/`), shown as the consoles' own
//! data managers did: the game's icon and name over the save. The names
//! and icons come from the games' own files ([`super::title_meta`]),
//! matched by title ID.

use std::path::{Path, PathBuf};

use super::title_meta::TitleMeta;
use super::{Card, Entry, Icon, mtime};

/// The title ID a save folder (relative to its tree) is named by, for a
/// game (not an update, DLC or system title): `high` must be `games`.
pub fn title_id(rel: &Path, games: &str) -> Option<u64> {
    let parts: Vec<String> = rel.iter().map(|p| p.to_string_lossy().into_owned()).collect();
    let (high, low) = match parts.as_slice() {
        [_, _, t, h, l, d] if t == "title" && d == "data" => (h, l),
        [u, s, h, l] if u == "usr" && s == "save" => (h, l),
        _ => return None,
    };
    if !high.eq_ignore_ascii_case(games) || low.len() != 8 {
        return None;
    }
    u64::from_str_radix(&format!("{high}{low}"), 16).ok()
}

/// The saves in `root`'s `folders` (from [`crate::launch::SaveTree`]),
/// named and drawn from `known` where a game's own files say what it is.
pub fn card(
    name: &str,
    root: &Path,
    folders: &[PathBuf],
    games: &str,
    known: &std::collections::BTreeMap<u64, TitleMeta>,
    note: Option<String>,
) -> Card {
    let mut entries = Vec::new();
    for rel in folders {
        let Some(id) = title_id(rel, games) else { continue };
        let path = root.join(rel);
        let (mut size, mut modified) = (0, 0);
        for f in walkdir::WalkDir::new(&path).into_iter().filter_map(Result::ok) {
            if f.file_type().is_file() {
                size += f.metadata().map_or(0, |m| m.len());
                modified = modified.max(mtime(f.path()));
            }
        }
        if size == 0 {
            continue;
        }
        let hex = format!("{id:016X}");
        let meta = known.get(&id);
        entries.push(Entry {
            id: rel.to_string_lossy().into_owned(),
            title: meta.and_then(|m| m.name.clone()).unwrap_or_else(|| hex.clone()),
            serial: Some(hex),
            size,
            modified,
            icon: Icon {
                frames: meta
                    .and_then(|m| m.icon.as_ref())
                    .and_then(|i| i.data_url())
                    .into_iter()
                    .collect(),
                ms: vec![],
            },
            path,
            ..Entry::default()
        });
    }
    // Named games first, by name; then the title IDs no game here names.
    entries.sort_by_key(|e| (Some(&e.title) == e.serial.as_ref(), e.title.to_lowercase()));
    Card {
        name: name.to_owned(),
        path: root.to_path_buf(),
        editable: false,
        note,
        entries,
        ..Card::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_folders_give_their_games_title_ids() {
        let ctr = Path::new("abc/def/title/00040000/00055d00/data");
        assert_eq!(title_id(ctr, "00040000"), Some(0x0004_0000_0005_5D00));
        // An update's or a system title's folder is no game's save.
        let update = Path::new("abc/def/title/0004000e/00055d00/data");
        assert_eq!(title_id(update, "00040000"), None);
        let cafe = Path::new("usr/save/00050000/10101c00");
        assert_eq!(title_id(cafe, "00050000"), Some(0x0005_0000_1010_1C00));
    }

    #[test]
    fn a_save_takes_its_game_s_name_and_icon() {
        let t = tempfile::tempdir().unwrap();
        let rel = PathBuf::from("usr/save/00050000/10101c00");
        std::fs::create_dir_all(t.path().join(&rel).join("user/80000001")).unwrap();
        std::fs::write(t.path().join(&rel).join("user/80000001/save.dat"), b"x").unwrap();
        // An empty folder (a game started once, saving nothing) is left out.
        std::fs::create_dir_all(t.path().join("usr/save/00050000/10143500")).unwrap();
        let folders = [rel.clone(), PathBuf::from("usr/save/00050000/10143500")];
        let mut known = std::collections::BTreeMap::new();
        known.insert(
            0x0005_0000_1010_1C00,
            TitleMeta {
                title_id: 0x0005_0000_1010_1C00,
                name: Some("Mario Kart 8".into()),
                icon: None,
            },
        );
        let c = card("Wii U", t.path(), &folders, "00050000", &known, None);
        assert_eq!(c.entries.len(), 1);
        assert_eq!(c.entries[0].title, "Mario Kart 8");
        assert_eq!(c.entries[0].serial.as_deref(), Some("0005000010101C00"));
        assert_eq!(c.entries[0].id, "usr/save/00050000/10101c00");
    }
}
