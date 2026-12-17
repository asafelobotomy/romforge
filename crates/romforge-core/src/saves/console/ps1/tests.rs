use super::*;

/// A single-save file of `blocks` blocks named `name`, titled "ＡＢ".
pub(crate) fn mcs(name: &str, blocks: usize) -> Vec<u8> {
    let mut head = vec![0u8; FRAME];
    head[..4].copy_from_slice(&FIRST.to_le_bytes());
    head[4..8].copy_from_slice(&((blocks * BLOCK) as u32).to_le_bytes());
    head[8..10].copy_from_slice(&END.to_le_bytes());
    head[0x0a..0x0a + name.len()].copy_from_slice(name.as_bytes());
    fix_checksum(&mut head);
    let mut data = vec![0u8; blocks * BLOCK];
    data[..4].copy_from_slice(b"SC\x11\x01");
    data[4..8].copy_from_slice(b"\x82\x60\x82\x61");
    data[0x62..0x64].copy_from_slice(&0x001fu16.to_le_bytes()); // colour 1: red
    data[FRAME] = 0x11; // pixels (0, 0) and (1, 0): colour 1
    for (i, b) in data.iter_mut().enumerate().skip(BLOCK) {
        *b = (i / BLOCK) as u8; // later blocks: their number
    }
    head.extend(data);
    head
}

#[test]
fn a_blank_card_has_fifteen_free_blocks_and_no_saves() {
    let c = Card::blank();
    assert_eq!(c.free().len(), SLOTS);
    assert!(c.saves().is_empty());
    assert_eq!(Card::read(&c.body), Some(c.clone()));
    assert_eq!(Card::read(&[0u8; 100]), None);
    let mut gme = b"123-456-STD".to_vec();
    gme.resize(3904, 0);
    gme.extend(&c.body);
    assert_eq!(Card::read(&gme).unwrap().prefix, 3904);
}

#[test]
fn a_save_goes_in_reads_back_and_comes_out_the_same() {
    let file = mcs("BASLUS-00892FF7", 2);
    let (card, first) = Card::blank().import(&file).unwrap();
    assert_eq!(first, 0);
    let saves = card.saves();
    assert_eq!(saves.len(), 1);
    let s = &saves[0];
    assert_eq!(s.blocks, vec![0, 1]);
    assert_eq!(s.name, "BASLUS-00892FF7");
    assert_eq!(s.title, "AB");
    assert_eq!(s.icon.len(), 1);
    assert_eq!(&s.icon[0].pixels[..8], &[255, 0, 0, 255, 255, 0, 0, 255]);
    assert_eq!(card.free().len(), SLOTS - 2);
    assert_eq!(card.export(0).unwrap(), file);
    // Each frame's checksum holds.
    for slot in 0..SLOTS {
        let f = card.frame(slot);
        assert_eq!(f[..FRAME - 1].iter().fold(0, |a, b| a ^ b), f[FRAME - 1]);
    }
}

#[test]
fn delete_frees_the_blocks_and_a_new_save_reuses_them() {
    let (card, _) = Card::blank().import(&mcs("BASLUS-00001A", 1)).unwrap();
    let (card, second) = card.import(&mcs("BASLUS-00002B", 3)).unwrap();
    assert_eq!(second, 1);
    let card = card.delete(0).unwrap();
    assert_eq!(card.saves().len(), 1);
    assert_eq!(card.state(0), 0xa1);
    assert!(card.free().contains(&0));
    // Not contiguous: block 0, then 4 and 5.
    let (card, at) = card.import(&mcs("BASLUS-00003C", 3)).unwrap();
    assert_eq!(at, 0);
    let s = card.save_at(0).unwrap();
    assert_eq!(s.blocks, vec![0, 4, 5]);
    assert_eq!(card.export(0).unwrap(), mcs("BASLUS-00003C", 3));
    assert!(card.delete(7).is_err());
}

#[test]
fn copies_are_refused_when_the_name_is_taken_or_the_card_full() {
    let (a, _) = Card::blank().import(&mcs("BASLUS-00001A", 1)).unwrap();
    let (b, at) = Card::blank().copy_from(&a, 0).unwrap();
    assert_eq!(b.save_at(at).unwrap().name, "BASLUS-00001A");
    assert!(b.copy_from(&a, 0).unwrap_err().contains("same name"));
    let (full, _) = Card::blank().import(&mcs("BASLUS-00009Z", 15)).unwrap();
    assert!(full.copy_from(&a, 0).unwrap_err().contains("0 free"));
    assert!(Card::blank().import(b"short").is_err());
}

#[test]
fn a_card_behind_a_header_keeps_it_when_written() {
    let mut vgs = b"VgsM".to_vec();
    vgs.resize(64, 7);
    vgs.extend(Card::blank().body);
    let c = Card::read(&vgs).unwrap();
    let out = c.to_file(&vgs);
    assert_eq!(out, vgs);
}
