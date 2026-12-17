use super::*;

fn entry(mode: u16, length: u32, cluster: u32, name: &str) -> Vec<u8> {
    let mut e = vec![0u8; ENTRY];
    e[..2].copy_from_slice(&mode.to_le_bytes());
    e[4..8].copy_from_slice(&length.to_le_bytes());
    e[0x10..0x14].copy_from_slice(&cluster.to_le_bytes());
    // Modified: 2004-03-02 12:00:00 in Japan (03:00 UTC).
    e[0x18..0x20].copy_from_slice(&[0, 0, 0, 12, 2, 3, 0xd4, 0x07]);
    e[0x40..0x40 + name.len()].copy_from_slice(name.as_bytes());
    e
}

/// A 64-cluster card (no ECC unless asked) with one save,
/// `BASLUS-20062GT4`: `icon.sys` and a 1500-byte `DATA`.
pub(crate) fn card_bytes(ecc: bool) -> Vec<u8> {
    let mut c = vec![0u8; 64 * CLUSTER];
    c[..MAGIC.len()].copy_from_slice(MAGIC);
    c[0x28..0x2a].copy_from_slice(&512u16.to_le_bytes());
    c[0x2a..0x2c].copy_from_slice(&2u16.to_le_bytes());
    c[0x30..0x34].copy_from_slice(&64u32.to_le_bytes());
    c[0x34..0x38].copy_from_slice(&16u32.to_le_bytes()); // allocation starts at 16
    c[0x38..0x3c].copy_from_slice(&48u32.to_le_bytes()); // 48 clusters for files
    c[0x3c..0x40].copy_from_slice(&0u32.to_le_bytes()); // root at 0
    c[0x50..0x54].copy_from_slice(&8u32.to_le_bytes()); // indirect FAT: cluster 8
    c[8 * CLUSTER..8 * CLUSTER + 4].copy_from_slice(&9u32.to_le_bytes()); // FAT: cluster 9
    let fat = |c: &mut Vec<u8>, rel: u32, next: Option<u32>| {
        let v = next.map_or(0xffff_ffff, |n| IN_USE | n);
        let at = 9 * CLUSTER + rel as usize * 4;
        c[at..at + 4].copy_from_slice(&v.to_le_bytes());
    };
    let put = |c: &mut Vec<u8>, rel: u32, off: usize, b: &[u8]| {
        let at = (16 + rel as usize) * CLUSTER + off;
        c[at..at + b.len()].copy_from_slice(b);
    };
    // Root: ., .., the save (3 entries over clusters 0 and 1).
    put(&mut c, 0, 0, &entry(0x8427, 3, 0, "."));
    put(&mut c, 0, ENTRY, &entry(0xa426, 0, 0, ".."));
    put(&mut c, 1, 0, &entry(0x8427, 4, 2, "BASLUS-20062GT4"));
    fat(&mut c, 0, Some(1));
    fat(&mut c, 1, None);
    // The save: ., .., icon.sys (cluster 4), DATA (5 then 6).
    put(&mut c, 2, 0, &entry(0x8427, 4, 2, "."));
    put(&mut c, 2, ENTRY, &entry(0xa426, 0, 0, ".."));
    put(&mut c, 3, 0, &entry(0x8497, 964, 4, "icon.sys"));
    put(&mut c, 3, ENTRY, &entry(0x8497, 1500, 5, "DATA"));
    fat(&mut c, 2, Some(3));
    fat(&mut c, 3, None);
    let mut icon = vec![0u8; 964];
    icon[..4].copy_from_slice(b"PS2D");
    icon[6..8].copy_from_slice(&8u16.to_le_bytes());
    let title = encoding_rs::SHIFT_JIS.encode("ＧＴ４　ＧａｍｅＤａｔａ").0;
    icon[0xc0..0xc0 + title.len()].copy_from_slice(&title);
    icon[0x10..0x14].copy_from_slice(&128u32.to_le_bytes()); // top left: red
    put(&mut c, 4, 0, &icon);
    fat(&mut c, 4, None);
    put(&mut c, 5, 0, &[1u8; CLUSTER]);
    put(&mut c, 6, 0, &[2u8; 1500 - CLUSTER]);
    fat(&mut c, 5, Some(6));
    fat(&mut c, 6, None);
    if !ecc {
        return c;
    }
    c.chunks(PAGE)
        .flat_map(|p| [p, &[0u8; 16][..]].concat())
        .collect()
}

#[test]
fn a_card_lists_its_saves_with_their_titles() {
    for ecc in [false, true] {
        let card = Card::read(card_bytes(ecc)).unwrap();
        let saves = card.saves();
        assert_eq!(saves.len(), 1);
        let s = &saves[0];
        assert_eq!(s.folder.name, "BASLUS-20062GT4");
        assert_eq!((s.title.as_str(), s.subtitle.as_str()), ("GT4", "GameData"));
        assert_eq!(s.colours[0], [255, 0, 0]);
        assert_eq!(s.size, 964 + 1500);
        assert_eq!(s.folder.modified, 1_078_196_400);
        let files = card.files(&s.folder);
        let data = card.file(files.iter().find(|f| f.name == "DATA").unwrap());
        assert_eq!(data.len(), 1500);
        assert!(data[..CLUSTER].iter().all(|&b| b == 1) && data[CLUSTER..].iter().all(|&b| b == 2));
    }
    assert!(Card::read(vec![0u8; 4096]).is_none());
}

#[test]
fn a_save_exports_as_a_psu() {
    let card = Card::read(card_bytes(false)).unwrap();
    let psu = card.export_psu("BASLUS-20062GT4").unwrap();
    // Folder, ., .., then icon.sys (1 cluster) and DATA (2 clusters).
    assert_eq!(psu.len(), 3 * ENTRY + ENTRY + CLUSTER + ENTRY + 2 * CLUSTER);
    assert_eq!(le32(&psu, 4), 4);
    assert_eq!(&psu[ENTRY + 0x40..ENTRY + 0x41], b".");
    assert!(card.export_psu("nope").is_none());
}
