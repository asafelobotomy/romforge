use std::io::{Cursor, Read};

use super::*;
use crate::rvz::Rvz;

/// A made-up key, from its name: no real key is ever in romforge.
pub(crate) fn made_up(name: &str) -> [u8; 16] {
    let h = hashes::sha1_of(name.as_bytes());
    std::array::from_fn(|i| h[i])
}

pub(crate) fn common() -> [u8; 16] {
    made_up("common")
}

fn title() -> [u8; 16] {
    made_up("title")
}
const SECTORS: usize = 70;
const PART: usize = 0x50000;
const DATA_AT: usize = PART + 0x20000;

/// A small Wii disc: one partition of 70 sectors whose data is laid out
/// like a GameCube disc (padding from seeds), encrypted with [`title`],
/// its key encrypted with [`common`]. Two hashes on the disc differ from
/// what its data hashes to, as some real discs have.
pub(crate) fn wii_image() -> Vec<u8> {
    let end = DATA_AT + SECTORS * SECTOR;
    let mut img = vec![0u8; end + 0x18000];
    img[..6].copy_from_slice(b"RFAK01");
    img[0x18..0x1C].copy_from_slice(&MAGIC);
    let put = |img: &mut Vec<u8>, at: usize, v: u32| img[at..at + 4].copy_from_slice(&v.to_be_bytes());
    put(&mut img, 0x40000, 1);
    put(&mut img, 0x40004, 0x40020 >> 2);
    put(&mut img, 0x40020, (PART >> 2) as u32);
    // The ticket and header.
    let tid = *b"\x00\x01\x00\x00RFAK";
    let mut enc = title();
    Cipher::new(&common()).encrypt(Some(&ticket_iv(tid)), &mut enc);
    img[PART + 0x1BF..PART + 0x1CF].copy_from_slice(&enc);
    img[PART + 0x1DC..PART + 0x1E4].copy_from_slice(&tid);
    put(&mut img, PART + 0x2B8, 0x20000 >> 2);
    put(&mut img, PART + 0x2BC, ((SECTORS * SECTOR) >> 2) as u32);
    img[PART + 0x8000..PART + 0x8100].fill(0x7E); // a TMD's worth of bytes
    for (i, b) in img[end..].iter_mut().enumerate() {
        *b = (i % 253) as u8;
    }
    let data = crate::rvz::tests::laid_out(SECTORS * DATA, 2);
    let cipher = Cipher::new(&title());
    for (b, chunk) in data.chunks(BLOCK_SECTORS * DATA).enumerate() {
        let n = chunk.len() / DATA;
        let mut made = hashes::make(chunk, n);
        if b == 0 {
            made[3][40..60].fill(0xEE);
            made[10][0x26C] = 1;
        }
        for s in 0..n {
            let at = DATA_AT + (b * BLOCK_SECTORS + s) * SECTOR;
            cipher.seal_sector(
                &made[s],
                &chunk[s * DATA..(s + 1) * DATA],
                &mut img[at..at + SECTOR],
            );
        }
    }
    img
}

pub(crate) fn keys() -> Keys {
    Keys {
        common: Some(common()),
        korean: None,
    }
}

#[test]
fn a_wii_disc_round_trips_with_its_odd_hashes() {
    let img = wii_image();
    let mut out = Cursor::new(Vec::new());
    write::write(|| Ok(&img[..]), img.len() as u64, &keys(), 3, &mut out).unwrap();
    let file = out.into_inner();
    assert!(file.len() < img.len() / 3, "{} of {}", file.len(), img.len());
    let rvz = Rvz::open(Cursor::new(&file)).unwrap().unwrap();
    assert_eq!(rvz.disc_type, crate::rvz::WII);
    let mut back = Vec::new();
    rvz.iso().unwrap().read_to_end(&mut back).unwrap();
    assert_eq!(back.len(), img.len());
    assert!(back == img, "the disc reads back byte for byte");
}

#[test]
fn the_layout_splits_at_the_fst_and_finds_the_padding() {
    let img = wii_image();
    let parts = layout::read(&mut &img[..], img.len() as u64, &keys()).unwrap();
    let [p] = &parts[..] else { panic!() };
    assert_eq!((p.start, p.data_start), (PART as u64, DATA_AT as u64));
    assert_eq!(p.split, (DATA_AT + 64 * SECTOR) as u64);
    assert_eq!(p.key, title());
    assert!(p.gaps.iter().any(|g| g.0 == 0x3460));
}

#[test]
fn without_the_right_key_nothing_is_written() {
    let img = wii_image();
    let write = |k: Keys| {
        let mut out = Cursor::new(Vec::new());
        write::write(|| Ok(&img[..]), img.len() as u64, &k, 1, &mut out)
            .unwrap_err()
            .to_string()
    };
    assert!(write(Keys::default()).contains("waiting for the Wii common key"));
    let wrong = Keys {
        common: Some(made_up("another")),
        korean: None,
    };
    assert!(write(wrong).contains("doesn't decrypt"));
    // A GameCube disc isn't a Wii disc.
    let gc = crate::rvz::tests::laid_out(0xC0000, 0);
    let mut out = Cursor::new(Vec::new());
    assert!(write::write(|| Ok(&gc[..]), gc.len() as u64, &keys(), 1, &mut out).is_err());
}

#[test]
fn hashes_and_exceptions() {
    let data = vec![7u8; 9 * DATA];
    let made = hashes::make(&data, 9);
    assert!(hashes::h0_matches(&made[8], &data[8 * DATA..]));
    // Sector 8 starts the second subgroup; H2 is the same everywhere.
    assert_ne!(made[0][0x280..0x320], made[8][0x280..0x320]);
    assert_eq!(made[0][0x340..0x3E0], made[8][0x340..0x3E0]);
    let mut theirs = made.clone();
    theirs[1][0x330] = 9; // padding: two overlapping places
    let ex = hashes::exceptions(&made, &theirs, 0);
    assert_eq!(ex.iter().map(|e| e.0).collect::<Vec<_>>(), [0x720, 0x72C]);
}

/// CBC as openssl does it (`openssl enc -aes-128-cbc -nopad`), with an IV
/// and without one (zeros), over two blocks.
#[test]
fn cbc_matches_openssl() {
    let cipher = Cipher::new(&std::array::from_fn(|i| i as u8));
    let iv: [u8; 16] = std::array::from_fn(|i| 15 - i as u8);
    let plain: [u8; 32] = std::array::from_fn(|i| i as u8);
    for (iv, sealed) in [
        (
            Some(&iv),
            "03a9c8fe778fb8a8668359542ad4d584bce873fe4bc2ba36d6d8742b27cdd457",
        ),
        (
            None,
            "0a940bb5416ef045f1c39458c653ea5a3cf456b4ca488aa383c79c98b34797cb",
        ),
    ] {
        let mut d = plain;
        cipher.encrypt(iv, &mut d);
        assert_eq!(crate::hash::hex(&d), sealed);
        cipher.decrypt(iv, &mut d);
        assert_eq!(d, plain);
    }
}
