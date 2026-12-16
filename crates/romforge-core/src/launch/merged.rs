//! A clone in a merged arcade set has no zip of its own: its ROMs are in
//! its parent's. MAME is told the set's name; a RetroArch core only gets a
//! file, and takes the set's name from that file's name.

use std::path::{Path, PathBuf};

use crate::systems::System;

/// The content path a RetroArch core is given for arcade `set` in `rom`:
/// `rom` itself, or `<rom's folder>/<set>.<ext>` when `rom` is another
/// set's archive (a merged clone in its parent's zip). That file need not
/// exist: the MAME and FBNeo cores take the set's name from the path and
/// look for its ROMs in the parent's archive beside it (libretro forum,
/// "How to play clones of merged MAME ROMs?").
pub(super) fn content(system: &System, set: &str, rom: &Path) -> PathBuf {
    let (Some(stem), Some(ext)) = (rom.file_stem(), rom.extension()) else {
        return rom.to_path_buf();
    };
    let archive = ["zip", "7z"].iter().any(|a| ext.eq_ignore_ascii_case(a));
    if !system.arcade || !archive || set.is_empty() || stem.to_string_lossy().eq_ignore_ascii_case(set) {
        return rom.to_path_buf();
    }
    rom.with_file_name(format!("{set}.{}", ext.to_string_lossy()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_merged_clone_is_named_by_its_set() {
        let arcade = crate::systems::by_key("Arcade").unwrap();
        let parent = Path::new("/g/Arcade/mslug.zip");
        assert_eq!(
            content(arcade, "mslugj", parent),
            Path::new("/g/Arcade/mslugj.zip")
        );
        assert_eq!(content(arcade, "mslug", parent), parent, "the parent itself");
        assert_eq!(content(arcade, "MSLUG", parent), parent);
        let seven = Path::new("/g/Arcade/mslug.7z");
        assert_eq!(content(arcade, "mslugj", seven), Path::new("/g/Arcade/mslugj.7z"));
        let chd = Path::new("/g/Arcade/kinst/kinst.chd");
        assert_eq!(content(arcade, "kinst2", chd), chd, "not an archive");
        let snes = crate::systems::by_key("SNES").unwrap();
        let zip = Path::new("/g/SNES/Game.zip");
        assert_eq!(content(snes, "Other", zip), zip, "only arcade sets");
    }
}
