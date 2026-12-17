//! The 3DS, Wii U and ScummVM views of the Saves page (milestone 27,
//! stage 3): the saves found in the emulators' trees, named from the
//! games' own files ([`crate::saves::console::title_meta`]) and from
//! ScummVM's detection.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::launch::{self, SaveTree};
use crate::saves::console::title_meta::{self, TitleMeta};
use crate::saves::console::{Card, scummvm, titles};
use crate::{Error, Library, systems};

const CTR_PATTERN: &[&str] = &["*", "*", "title", "*", "*", "data"];

impl Library {
    /// 3DS or Wii U saves: each tree the emulators keep them in, a card.
    pub(super) fn title_cards(
        &self,
        sys: &systems::System,
        home: &crate::home::Home,
        user: Option<&launch::existing::UserDirs>,
        note: Option<String>,
    ) -> Result<Vec<Card>, Error> {
        let wiiu = sys.key == systems::key!("Wii U");
        let mut trees: Vec<(String, SaveTree)> = Vec::new();
        if wiiu {
            trees.extend(launch::save_tree("cemu", home, user).map(|t| ("Cemu".to_owned(), t)));
        } else {
            // RomForge's own SD card, then each of Citra's line using yours.
            let own = home.saves().join(sys.key).join("sdmc/Nintendo 3DS");
            trees.push((
                "SD card".to_owned(),
                SaveTree {
                    system: systems::key!("Nintendo 3DS"),
                    root: own,
                    pattern: CTR_PATTERN,
                },
            ));
            for (name, label) in [("azahar", "Azahar"), ("lime3ds", "Lime3DS"), ("citra", "Citra")] {
                if let Some(t) = launch::save_tree(name, home, user) {
                    trees.push((format!("{label}'s SD card"), t));
                }
            }
        }
        let mut seen = std::collections::BTreeSet::new();
        trees.retain(|(_, t)| t.root.is_dir() && seen.insert(t.root.clone()));
        if trees.is_empty() {
            return Ok(Vec::new());
        }
        let (mut known, names) = self.title_metas(sys, wiiu)?;
        let games = if wiiu { "00050000" } else { "00040000" };
        let mut out = Vec::new();
        for (name, tree) in trees {
            let folders = tree.folders();
            if wiiu {
                installed_wiiu(&tree.root, &folders, &mut known);
            }
            let mut card = titles::card(&name, &tree.root, &folders, games, &known, note.clone());
            for e in &mut card.entries {
                let id = e.serial.as_deref().and_then(|s| u64::from_str_radix(s, 16).ok());
                e.game = id.and_then(|id| names.get(&id).cloned());
            }
            out.push(card);
        }
        Ok(out)
    }

    /// Title ID -> what the system's games' own files say, and the
    /// library's name for that game, for the games matched (or named by
    /// you) on it.
    #[allow(clippy::type_complexity)]
    fn title_metas(
        &self,
        sys: &systems::System,
        wiiu: bool,
    ) -> Result<(BTreeMap<u64, TitleMeta>, BTreeMap<u64, String>), Error> {
        let (mut out, mut names) = (BTreeMap::new(), BTreeMap::new());
        let mut tried = std::collections::BTreeSet::new();
        for (path, game) in self.system_game_files(sys)? {
            if path.contains('#') {
                continue;
            }
            let p = PathBuf::from(&path);
            let ext = p
                .extension()
                .map(|e| e.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            let meta = if wiiu {
                // A title folder's files share one meta/: read it once.
                let key = if ext == "wua" {
                    p.clone()
                } else {
                    match p.ancestors().skip(1).find(|d| d.join("meta/meta.xml").is_file()) {
                        Some(d) => d.to_path_buf(),
                        None => continue,
                    }
                };
                if !tried.insert(key) {
                    continue;
                }
                title_meta::wiiu(&p)
            } else if matches!(ext.as_str(), "3ds" | "cci" | "cxi" | "cia") {
                title_meta::ctr(&p)
            } else {
                None
            };
            if let Some(mut m) = meta {
                names.entry(m.title_id).or_insert_with(|| game.clone());
                m.name.get_or_insert(game);
                out.entry(m.title_id).or_insert(m);
            }
        }
        Ok((out, names))
    }

    /// (path, game) of every file matched by hash or named by you on `sys`.
    fn system_game_files(&self, sys: &systems::System) -> Result<Vec<(String, String)>, Error> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT f.path, g.name FROM files f
               JOIN matches m ON m.file_id = f.file_id JOIN roms r ON r.rom_id = m.rom_id
               JOIN games g ON g.game_id = r.game_id JOIN dats d ON d.dat_id = g.dat_id
              WHERE d.system_id = ?1
             UNION
             SELECT f.path, mi.title FROM files f
               JOIN manual_ids mi ON mi.sha1 = f.sha1 AND mi.size = f.size
              WHERE mi.system_id = ?1",
        )?;
        let rows = stmt.query_map([sys.id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// ScummVM's saves in `dir`, a card a game, named as ScummVM's
    /// detection named the game.
    pub(super) fn scummvm_cards(&self, dir: &Path) -> Result<Vec<Card>, Error> {
        let mut names: BTreeMap<String, String> = BTreeMap::new();
        let mut stmt = self
            .conn
            .prepare_cached("SELECT code, title FROM scummvm_ids ORDER BY path")?;
        for r in stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (code, title) = r?;
            // `scumm:monkey` -> `monkey`, the target ScummVM names saves by.
            let id = code.rsplit(':').next().unwrap_or(&code).to_owned();
            names.entry(id).or_insert(title);
        }
        Ok(scummvm::cards(dir, |target| {
            names
                .get(target)
                .or_else(|| names.get(target.split('-').next()?))
                .cloned()
        }))
    }
}

/// Cemu's installed titles keep their `meta/` in `usr/title/<high>/<low>/`.
fn installed_wiiu(mlc: &Path, folders: &[PathBuf], known: &mut BTreeMap<u64, TitleMeta>) {
    for rel in folders {
        let Some(id) = titles::title_id(rel, "00050000") else {
            continue;
        };
        if known.contains_key(&id) {
            continue;
        }
        let meta = mlc.join(format!(
            "usr/title/{:08x}/{:08x}/meta",
            id >> 32,
            id & 0xffff_ffff
        ));
        if let Ok(xml) = std::fs::read(meta.join("meta.xml"))
            && let Some(m) =
                title_meta::wiiu_meta(&xml, std::fs::read(meta.join("iconTex.tga")).ok().as_deref())
        {
            known.insert(id, m);
        }
    }
}
