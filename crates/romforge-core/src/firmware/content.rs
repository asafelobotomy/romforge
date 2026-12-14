//! A file an emulator finds by what is in it rather than by its name
//! (RetroBIOS's `found_by: content`): PCSX2 and its kin take any PS2 BIOS
//! image in their BIOS folder, whatever it is called. Only the kinds
//! romforge can tell are looked for: a PS2 BIOS by its romdir.

use std::io::Read;
use std::path::{Path, PathBuf};

use super::FileReq;

/// How far into an image its romdir is looked for (PS2 BIOSes keep it near
/// the start, at 0x2700 or so).
const HEAD: u64 = 1 << 20;

/// The most romdir entries walked before giving up on an end.
const MOST: usize = 512;

/// The first file in `dir` (by name) that `f` takes by its contents, when
/// its list says how to tell one: `None` for any other kind of file.
pub(super) fn find(f: &FileReq, dir: &Path) -> Option<PathBuf> {
    if !f.romdir {
        return None;
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    files.sort();
    files.into_iter().find(|p| fits(f, p))
}

/// `p`'s size is within `f`'s bounds and it holds a PS2 romdir.
fn fits(f: &FileReq, p: &Path) -> bool {
    let Ok(len) = std::fs::metadata(p).map(|m| m.len()) else {
        return false;
    };
    if f.min_size.is_some_and(|m| len < m) || f.max_size.is_some_and(|m| len > m) {
        return false;
    }
    let mut head = Vec::new();
    std::fs::File::open(p)
        .and_then(|file| file.take(HEAD).read_to_end(&mut head))
        .is_ok()
        && has_romdir(&head)
}

/// A PS2 BIOS's romdir: 16-byte entries on a 16-byte boundary, each a
/// 10-byte NUL-padded name, from `RESET` on and holding a `ROMVER`, ended
/// by an entry with no name.
pub(super) fn has_romdir(data: &[u8]) -> bool {
    let padded = |s: &[u8]| {
        let mut n = [0u8; 10];
        n[..s.len()].copy_from_slice(s);
        n
    };
    let (reset, romver) = (padded(b"RESET"), padded(b"ROMVER"));
    let entries = data.as_chunks::<16>().0;
    let Some(start) = entries.iter().position(|e| e[..10] == reset) else {
        return false;
    };
    entries[start..]
        .iter()
        .take(MOST)
        .take_while(|e| e[0] != 0)
        .any(|e| e[..10] == romver)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up image: filler, then a romdir of `names` at 0x2700.
    fn image(names: &[&str], len: usize) -> Vec<u8> {
        let mut d = vec![0xffu8; len];
        for (i, n) in names.iter().enumerate() {
            let at = 0x2700 + i * 16;
            d[at..at + 16].fill(0);
            d[at..at + n.len()].copy_from_slice(n.as_bytes());
        }
        let end = 0x2700 + names.len() * 16;
        d[end..end + 16].fill(0);
        d
    }

    #[test]
    fn a_romdir_needs_reset_then_romver() {
        assert!(has_romdir(&image(
            &["RESET", "ROMDIR", "EXTINFO", "ROMVER"],
            0x4000
        )));
        assert!(!has_romdir(&image(&["RESET", "ROMDIR", "EXTINFO"], 0x4000)));
        assert!(!has_romdir(&image(&["ROMDIR", "ROMVER"], 0x4000)));
        assert!(!has_romdir(&[0xff; 0x4000]));
    }

    #[test]
    fn a_bios_is_found_by_contents_within_its_sizes() {
        let t = tempfile::tempdir().unwrap();
        let f = FileReq {
            name: "ps2-0230a-20080220.bin".into(),
            romdir: true,
            min_size: Some(0x4000),
            max_size: Some(0x8000),
            ..FileReq::default()
        };
        std::fs::write(t.path().join("a-small.bin"), image(&["RESET", "ROMVER"], 0x3000)).unwrap();
        std::fs::write(t.path().join("b-junk.bin"), vec![0xffu8; 0x4000]).unwrap();
        assert_eq!(find(&f, t.path()), None);
        let good = t.path().join("SCPH-39001_BIOS_V7_USA_160.BIN");
        std::fs::write(&good, image(&["RESET", "ROMDIR", "ROMVER"], 0x4000)).unwrap();
        assert_eq!(find(&f, t.path()), Some(good));
        let other = FileReq { romdir: false, ..f };
        assert_eq!(find(&other, t.path()), None, "only kinds romforge can tell");
    }

    #[test]
    fn aliases_groups_and_contents_are_read_from_the_list() {
        let doc = serde_json::json!({"items": [{"id": "x", "profile": {"files": [
            {"name": "colecovision.rom", "required": true, "aliases": ["coleco.rom", "../up.rom"]},
            {"name": "cgrom.dat", "required": true, "group": "font"},
            {"name": "boot.rom", "required": true, "group": {"boot": 1}},
            {"name": "ps2.bin", "required": true, "found_by": "content",
             "validation": ["size", "romdir"], "min_size": 4, "max_size": 8}
        ]}}]});
        let (profiles, _) = super::super::data::parse(doc.to_string().as_bytes()).unwrap();
        let files = &profiles[0].files;
        assert_eq!(
            files[0].aliases,
            ["coleco.rom"],
            "an alias can't leave the folder"
        );
        assert_eq!(files[1].variant_group.as_deref(), Some("font"));
        assert_eq!(files[2].variant_group, None);
        assert!(files[3].romdir && !files[0].romdir);
        assert_eq!((files[3].min_size, files[3].max_size), (Some(4), Some(8)));
    }
}
