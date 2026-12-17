use std::io::Read;

use super::*;

fn gamecube_image(size: usize) -> Vec<u8> {
    laid_out(size, 0)
}

/// A small GameCube image laid out as a real one: header, apploader, DOL,
/// FST with two files, and each 32 KiB block's padding from its own seed.
/// With `shift` 2, a Wii partition's data (offsets kept divided by 4).
pub(super) fn laid_out(size: usize, shift: u32) -> Vec<u8> {
    let mut img = vec![0u8; size];
    let seed = |block: usize| -> [u32; junk::SEED_WORDS] {
        std::array::from_fn(|i| (block as u32 * 7919 + i as u32).wrapping_mul(0x9E37_79B9))
    };
    // Padding everywhere first, then the data over it.
    for block in 0..size.div_ceil(junk::BLOCK) {
        let from = block * junk::BLOCK;
        let len = junk::BLOCK.min(size - from);
        img[from..from + len].copy_from_slice(&junk::generate(&seed(block), 0, len));
    }
    let put = |img: &mut Vec<u8>, at: usize, v: u32| img[at..at + 4].copy_from_slice(&v.to_be_bytes());
    img[..0x2460].fill(0);
    img[..6].copy_from_slice(b"GALE01");
    img[0x1C..0x20].copy_from_slice(&[0xC2, 0x33, 0x9F, 0x3D]);
    let (dol, fst) = (0x10000usize, 0x30000usize);
    put(&mut img, 0x420, (dol >> shift) as u32);
    put(&mut img, 0x424, (fst >> shift) as u32);
    put(&mut img, 0x428, 36 >> shift);
    put(&mut img, 0x2454, 0x1000); // apploader 0x20 + 0x1000
    img[0x2460..0x2460 + 0x1000].fill(0xAA);
    // DOL: one text section of 0x5000 bytes at 0x100.
    img[dol..dol + 0x100].fill(0);
    put(&mut img, dol, 0x100);
    put(&mut img, dol + 0x90, 0x5000);
    img[dol + 0x100..dol + 0x5100].fill(0x5D);
    // FST: root (3 entries) and two files, one ending mid-block.
    img[fst..fst + 36].fill(0);
    img[fst] = 1;
    put(&mut img, fst + 8, 3);
    put(&mut img, fst + 16, 0x40000 >> shift);
    put(&mut img, fst + 20, 0x9876);
    put(&mut img, fst + 28, 0x60004 >> shift);
    put(&mut img, fst + 32, 0x20);
    for (at, len, v) in [(0x40000usize, 0x9876usize, 0x11u8), (0x60004, 0x20, 0x22)] {
        for (i, b) in img[at..at + len].iter_mut().enumerate() {
            *b = v ^ (i % 251) as u8;
        }
    }
    img
}

#[test]
fn a_gamecube_disc_round_trips_and_its_padding_packs() {
    let img = gamecube_image(0xC0000 + 0x1234);
    let mut out = std::io::Cursor::new(Vec::new());
    write::write(|| Ok(&img[..]), img.len() as u64, 2, &mut out).unwrap();
    let file = out.into_inner();
    assert!(
        file.len() < img.len() / 4,
        "padding packs: {} of {}",
        file.len(),
        img.len()
    );
    let rvz = Rvz::open(std::io::Cursor::new(&file)).unwrap().unwrap();
    assert_eq!(rvz.iso_size, img.len() as u64);
    let mut back = Vec::new();
    rvz.iso().unwrap().read_to_end(&mut back).unwrap();
    assert!(back == img, "the image reads back byte for byte");
    // Not an RVZ: nothing.
    assert!(Rvz::open(std::io::Cursor::new(&img)).unwrap().is_none());
}

#[test]
fn the_layout_comes_from_the_header_and_fst() {
    let img = gamecube_image(0xC0000);
    let ranges = gc::data_ranges(&mut &img[..], img.len() as u64, 0).unwrap();
    assert_eq!(
        ranges,
        [
            (0, 0x3460),
            (0x10000, 0x15100),
            (0x30000, 0x30024),
            (0x40000, 0x49876),
            (0x60004, 0x60024)
        ]
    );
}

#[test]
fn sizes_in_a_forged_header_are_errors_not_allocations() {
    let img = gamecube_image(0xC0000);
    let mut out = std::io::Cursor::new(Vec::new());
    write::write(|| Ok(&img[..]), img.len() as u64, 2, &mut out).unwrap();
    let good = out.into_inner();
    let forged = |at: usize, bytes: &[u8]| {
        let mut f = good.clone();
        f[at..at + bytes.len()].copy_from_slice(bytes);
        Rvz::open(std::io::Cursor::new(f))
    };
    // An image of 2^63 bytes; a 4 GiB raw-data table; a 1 GiB chunk.
    assert!(forged(0x24, &(1u64 << 63).to_be_bytes()).is_err());
    assert!(forged(HEAD_LEN + 0xC0, &0xFFFF_FFF0u32.to_be_bytes()).is_err());
    assert!(forged(HEAD_LEN + 12, &(1u32 << 30).to_be_bytes()).is_err());

    // An image claiming more than its groups hold reads the rest as zeros,
    // a little at a time.
    let rvz = forged(0x24, &(img.len() as u64 + (3 << 20)).to_be_bytes())
        .unwrap()
        .unwrap();
    let mut back = Vec::new();
    rvz.iso().unwrap().read_to_end(&mut back).unwrap();
    assert_eq!(back.len(), img.len() + (3 << 20));
    assert!(back[img.len()..].iter().all(|&b| b == 0));
}

/// A hand-made uncompressed GameCube RVZ of 1 MiB: one raw-data range
/// (`size`, `first_group`, `groups`) and one empty group.
fn one_range(size: u64, first_group: u32, groups: u32) -> Vec<u8> {
    let (raw_at, group_at) = (HEAD_LEN + DISC_LEN, HEAD_LEN + DISC_LEN + RAW_LEN);
    let mut f = vec![0u8; group_at + GROUP_LEN];
    let put32 = |f: &mut Vec<u8>, at: usize, v: u32| f[at..at + 4].copy_from_slice(&v.to_be_bytes());
    let put64 = |f: &mut Vec<u8>, at: usize, v: u64| f[at..at + 8].copy_from_slice(&v.to_be_bytes());
    f[..4].copy_from_slice(&MAGIC);
    put64(&mut f, 0x24, 1 << 20);
    let d = HEAD_LEN;
    put32(&mut f, d, GAMECUBE);
    put32(&mut f, d + 12, 0x8000);
    put32(&mut f, d + 0xB4, 1);
    put64(&mut f, d + 0xB8, raw_at as u64);
    put32(&mut f, d + 0xC0, RAW_LEN as u32);
    put32(&mut f, d + 0xC4, 1);
    put64(&mut f, d + 0xC8, group_at as u64);
    put32(&mut f, d + 0xD0, GROUP_LEN as u32);
    put64(&mut f, raw_at, 0x80);
    put64(&mut f, raw_at + 8, size);
    put32(&mut f, raw_at + 16, first_group);
    put32(&mut f, raw_at + 20, groups);
    f
}

/// Counts in a forged range are errors: a few hundred bytes used to ask
/// for gigabytes (a plan entry per claimed group) and abort the scan.
#[test]
fn a_forged_range_is_an_error_not_an_allocation() {
    let iso = |f: Vec<u8>| Rvz::open(std::io::Cursor::new(f)).unwrap().unwrap().iso();
    let mut back = Vec::new();
    iso(one_range(0x7F80, 0, 1))
        .unwrap()
        .read_to_end(&mut back)
        .unwrap();
    assert_eq!(back, vec![0u8; 1 << 20], "the hand-made file is otherwise sound");
    assert!(one_range(1 << 62, 0, u32::MAX).len() < 400);
    assert!(iso(one_range(1 << 62, 0, u32::MAX)).is_err());
    assert!(iso(one_range(0x7F80, u32::MAX, 1)).is_err());
}
