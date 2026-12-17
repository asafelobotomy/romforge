//! A core of its own save folder (PLAN.md, "One `.srm` per core?"):
//! RetroArch's sort-by-core is off, so a system's cores share
//! `Saves/<system>/<game>.srm`. Where two cores write that name in formats
//! the other can't read, the second core saves in `Saves/<system>/<core>/`
//! instead, set in the system's `systems/<system>.cfg` (the `--appendconfig`
//! file, written on every start) for that start only.
//!
//! - Nintendo DS: melonDS and DeSmuME both write `<game>.srm`; DeSmuME's
//!   ends in its backup footer (`|-DESMUME SAVE-|`, `mc.cpp`) and melonDS
//!   reads neither way. DeSmuME gets `desmume/`.
//!
//! Nothing is lost: while the system folder holds this game's save in the
//! core's own format and its folder has none, the core keeps using the
//! system folder.

use std::path::Path;

use crate::home::Home;
use crate::launch::owned::Prepare;
use crate::systems::{System, key};

/// (core, system key) whose saves are kept in a folder of the core's own.
pub(crate) const OWN_FOLDER: &[(&str, &str)] = &[("desmume", key!("Nintendo DS"))];

/// The end of every save DeSmuME writes.
const DESMUME_FOOTER: &[u8] = b"|-DESMUME SAVE-|";

/// Whether `p` is a save `core` wrote (by its format).
fn written_by(core: &str, p: &Path) -> bool {
    match core {
        "desmume" => std::fs::read(p).is_ok_and(|b| b.ends_with(DESMUME_FOOTER)),
        _ => false,
    }
}

/// Point `core`'s saves at its own folder, when it has one on `system`.
pub(in crate::launch) fn apply(home: &Home, system: &System, core: &str, content: &Path, p: &mut Prepare) {
    if !OWN_FOLDER.iter().any(|(c, s)| *c == core && *s == system.key) {
        return;
    }
    let saves = home.saves().join(system.key);
    let own = saves.join(core);
    if let Some(stem) = content.file_stem() {
        let name = format!("{}.srm", stem.to_string_lossy());
        if !own.join(&name).exists() && written_by(core, &saves.join(&name)) {
            return;
        }
    }
    let file = format!("{}.cfg", system.key);
    let mut set = false;
    for w in p
        .writes
        .iter_mut()
        .filter(|w| w.path.ends_with(Path::new("systems").join(&file)))
    {
        for (_, v) in w.keys.iter_mut().filter(|(k, _)| k == "savefile_directory") {
            *v = own.to_string_lossy().into_owned();
            set = true;
        }
    }
    if set {
        p.dirs.push(own);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launch::owned::{ConfigWrite, Format};

    fn prepare(saves: &Path) -> Prepare {
        Prepare {
            writes: vec![ConfigWrite {
                path: Path::new("/cfg/systems/Nintendo DS.cfg").to_path_buf(),
                format: Format::RetroArch,
                keys: vec![("savefile_directory".into(), saves.to_string_lossy().into_owned())],
                remove: Vec::new(),
            }],
            ..Prepare::default()
        }
    }

    #[test]
    fn desmume_saves_in_its_own_folder_unless_its_save_is_in_the_old_one() {
        let t = tempfile::tempdir().unwrap();
        let home = Home::create(t.path()).unwrap();
        let ds = crate::systems::by_key("Nintendo DS").unwrap();
        let saves = home.saves().join(ds.key);
        std::fs::create_dir_all(&saves).unwrap();
        let rom = Path::new("/g/Game.nds");

        // melonDS: as it was.
        let mut p = prepare(&saves);
        apply(&home, ds, "melonds", rom, &mut p);
        assert_eq!(p, prepare(&saves));

        // DeSmuME, with melonDS's save there: its own folder.
        std::fs::write(saves.join("Game.srm"), [0u8; 64]).unwrap();
        let mut p = prepare(&saves);
        apply(&home, ds, "desmume", rom, &mut p);
        assert_eq!(p.writes[0].keys[0].1, saves.join("desmume").to_string_lossy());
        assert_eq!(p.dirs, vec![saves.join("desmume")]);

        // DeSmuME's own save in the system folder: it keeps using it.
        std::fs::write(saves.join("Game.srm"), [&[0u8; 64][..], DESMUME_FOOTER].concat()).unwrap();
        let mut p = prepare(&saves);
        apply(&home, ds, "desmume", rom, &mut p);
        assert_eq!(p, prepare(&saves));
    }
}
