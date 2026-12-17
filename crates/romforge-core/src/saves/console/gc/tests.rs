use super::raw::Raw;
use super::*;

/// A GCI of two blocks: an RGB5A3 banner (all red) and two CI8 icon frames
/// on a shared palette, comment "Hello" / "World".
pub(crate) fn gci(code: &[u8; 4], name: &str) -> Vec<u8> {
    let mut e = vec![0u8; ENTRY];
    e[..4].copy_from_slice(code);
    e[4..6].copy_from_slice(b"01");
    e[6] = 0xff;
    e[7] = 2; // banner: RGB5A3
    e[8..8 + name.len()].copy_from_slice(name.as_bytes());
    e[0x28..0x2c].copy_from_slice(&100u32.to_be_bytes());
    e[0x2c..0x30].copy_from_slice(&0u32.to_be_bytes()); // images at 0
    e[0x30..0x32].copy_from_slice(&0b0101u16.to_be_bytes()); // icons 0, 1: CI8 shared
    e[0x32..0x34].copy_from_slice(&0b1001u16.to_be_bytes()); // speeds 1, 2
    e[0x38..0x3a].copy_from_slice(&2u16.to_be_bytes());
    let comment = 6144 + 2 * 1024 + 512;
    e[0x3c..0x40].copy_from_slice(&(comment as u32).to_be_bytes());
    let mut d = vec![0u8; 2 * BLOCK];
    for px in d[..6144].as_chunks_mut::<2>().0 {
        px.copy_from_slice(&0xfc00u16.to_be_bytes());
    }
    d[6144 + 1024] = 1; // frame 2, first pixel: colour 1
    let pal = 6144 + 2048;
    d[pal + 2..pal + 4].copy_from_slice(&0x83e0u16.to_be_bytes()); // green
    d[comment..comment + 5].copy_from_slice(b"Hello");
    d[comment + 32..comment + 37].copy_from_slice(b"World");
    [e, d].concat()
}

#[test]
fn a_gci_shows_its_banner_icon_and_comment() {
    let bytes = gci(b"GALE", "SuperSmashBros");
    let g = Gci::read(&bytes).unwrap();
    let s = g.shown();
    assert_eq!(s.code, "GALE01");
    assert_eq!(s.file_name, "SuperSmashBros");
    assert_eq!((s.title.as_str(), s.subtitle.as_str()), ("Hello", "World"));
    assert_eq!(s.blocks, 2);
    assert_eq!(s.modified, Y2K + 100);
    let banner = s.banner.unwrap();
    assert_eq!((banner.width, banner.height), (96, 32));
    assert_eq!(&banner.pixels[..4], &[255, 0, 0, 255]);
    assert_eq!(s.icon.len(), 2);
    assert_eq!((s.icon[0].1, s.icon[1].1), (66, 133));
    assert_eq!(&s.icon[1].0.pixels[..4], &[0, 255, 0, 255]);
    assert_eq!(g.dolphin_name(), "01-GALE-SuperSmashBros.gci");
    assert_eq!(g.file(), bytes);
    assert!(Gci::read(&bytes[..100]).is_none());
}

#[test]
fn a_folder_of_gcis_is_a_card() {
    let dir = tempfile::tempdir().unwrap();
    let usa = dir.path().join("USA");
    std::fs::create_dir(&usa).unwrap();
    std::fs::write(usa.join("01-GALE-a.gci"), gci(b"GALE", "a")).unwrap();
    std::fs::write(usa.join("notes.txt"), b"x").unwrap();
    let cards = cards(dir.path());
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].entries.len(), 1);
    assert_eq!(cards[0].free, FOLDER_BLOCKS - 2);
    assert_eq!(cards[0].entries[0].serial.as_deref(), Some("GALE01"));
}

/// A 4-megabit raw card (64 blocks) with `save` in blocks 6 and 8, as the
/// newer copy of the directory (block 2) and of the map (block 4) say.
fn raw_card(save: &[u8]) -> Vec<u8> {
    let mut b = vec![0u8; 64 * BLOCK];
    b[0x22..0x24].copy_from_slice(&4u16.to_be_bytes());
    for dir in [1, 2] {
        let d = &mut b[dir * BLOCK..(dir + 1) * BLOCK];
        d[..127 * ENTRY].fill(0xff);
    }
    // Block 2's directory is newer and holds the save at block 6.
    let d2 = 2 * BLOCK;
    b[d2..d2 + ENTRY].copy_from_slice(&save[..ENTRY]);
    b[d2 + 0x36..d2 + 0x38].copy_from_slice(&6u16.to_be_bytes());
    b[d2 + 0x1ffa..d2 + 0x1ffc].copy_from_slice(&1u16.to_be_bytes());
    let bat = 4 * BLOCK;
    b[bat + 0x04..bat + 0x06].copy_from_slice(&3u16.to_be_bytes());
    b[bat + 0x06..bat + 0x08].copy_from_slice(&57u16.to_be_bytes());
    b[bat + 0x0a + 2..bat + 0x0a + 4].copy_from_slice(&8u16.to_be_bytes()); // 6 -> 8
    b[bat + 0x0a + 6..bat + 0x0a + 8].copy_from_slice(&0xffffu16.to_be_bytes());
    b[6 * BLOCK..7 * BLOCK].copy_from_slice(&save[ENTRY..ENTRY + BLOCK]);
    b[8 * BLOCK..9 * BLOCK].copy_from_slice(&save[ENTRY + BLOCK..]);
    b
}

#[test]
fn a_raw_card_reads_its_newer_directory_and_gives_gcis() {
    let save = gci(b"GZLJ", "zelda");
    let raw = Raw::read(&raw_card(&save)).unwrap();
    assert_eq!((raw.blocks, raw.free), (59, 57));
    assert_eq!(raw.saves.len(), 1);
    let g = raw.gci(0).unwrap();
    // The directory entry names its own first block; the GCI's data match.
    assert_eq!(g.data, &save[ENTRY..]);
    assert_eq!(g.shown().code, "GZLJ01");
    assert!(Raw::read(&[0u8; 100]).is_none());
}
