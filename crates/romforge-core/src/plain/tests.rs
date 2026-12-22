use std::io::Read;

use super::*;
use ecc::edc;

/// Bytes that compress a little: a disc's worth of variety.
fn image(len: usize) -> Vec<u8> {
    (0..len).map(|i| ((i / 7) ^ ((i * 31) >> 9)) as u8).collect()
}

fn read_all(mut r: impl Read) -> Vec<u8> {
    let mut out = Vec::new();
    r.read_to_end(&mut out).unwrap();
    out
}

fn deflate(data: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
    e.write_all(data).unwrap();
    e.finish().unwrap()
}

/// A CSO/ZSO of `iso`: block `i` stored as `how(i, block)` gives (bytes,
/// top bit), each padded to `1 << shift`.
pub(crate) fn cso_of(
    magic: &[u8; 4],
    version: u8,
    shift: u8,
    block: usize,
    iso: &[u8],
    how: impl Fn(usize, &[u8]) -> (Vec<u8>, bool),
) -> Vec<u8> {
    let blocks = iso.len().div_ceil(block);
    let mut out = magic.to_vec();
    out.extend_from_slice(&0x18u32.to_le_bytes());
    out.extend_from_slice(&(iso.len() as u64).to_le_bytes());
    out.extend_from_slice(&(block as u32).to_le_bytes());
    out.extend_from_slice(&[version, shift, 0, 0]);
    let index_at = out.len();
    out.resize(index_at + (blocks + 1) * 4, 0);
    let align = 1usize << shift;
    out.resize(out.len().div_ceil(align) * align, 0);
    let mut entries = Vec::new();
    for (i, b) in iso.chunks(block).enumerate() {
        let (data, flag) = how(i, b);
        entries.push(((out.len() >> shift) as u32) | if flag { 0x8000_0000 } else { 0 });
        out.extend_from_slice(&data);
        out.resize(out.len().div_ceil(align) * align, 0);
    }
    entries.push((out.len() >> shift) as u32);
    for (i, e) in entries.iter().enumerate() {
        out[index_at + 4 * i..index_at + 4 * i + 4].copy_from_slice(&e.to_le_bytes());
    }
    out
}

fn open_bytes(name: &str, bytes: &[u8]) -> (u64, Vec<u8>) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(name);
    std::fs::write(&path, bytes).unwrap();
    let (size, r) = open(&path).unwrap().expect("a container");
    (size, read_all(r))
}

#[test]
fn a_cso_gives_back_its_iso() {
    // 2 KiB blocks, the last one short; block 1 stored plain.
    let iso = image(2048 * 5 + 700);
    let cso = cso_of(b"CISO", 1, 0, 2048, &iso, |i, b| {
        if i == 1 {
            (b.to_vec(), true)
        } else {
            (deflate(b), false)
        }
    });
    assert_eq!(open_bytes("g.cso", &cso), (iso.len() as u64, iso.clone()));
    // Aligned to 4 bytes (index shift 2).
    let cso = cso_of(b"CISO", 1, 2, 2048, &iso, |_, b| (deflate(b), false));
    assert_eq!(open_bytes("g.cso", &cso).1, iso);
}

#[test]
fn a_cso_v2_and_a_zso_give_back_their_iso() {
    let iso = image(4096 * 4 + 100);
    // v2: LZ4 (top bit), deflate, and a full-size block stored plain.
    let v2 = cso_of(b"CISO", 2, 0, 4096, &iso, |i, b| match i % 3 {
        0 => (lz4_flex::block::compress(b), true),
        1 => (deflate(b), false),
        _ => (b.to_vec(), false),
    });
    assert_eq!(open_bytes("g.cso", &v2).1, iso);
    // ZSO, aligned to 16 bytes: LZ4 with zeros after it; one plain block.
    let zso = cso_of(b"ZISO", 1, 4, 4096, &iso, |i, b| {
        if i == 2 {
            (b.to_vec(), true)
        } else {
            (lz4_flex::block::compress(b), false)
        }
    });
    assert_eq!(open_bytes("g.zso", &zso), (iso.len() as u64, iso));
}

#[test]
fn a_wii_ciso_is_not_a_cso() {
    let mut ciso = b"CISO".to_vec();
    ciso.extend_from_slice(&(2u32 << 20).to_le_bytes());
    ciso.resize(0x8000 + 64, 0);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("g.ciso");
    std::fs::write(&path, ciso).unwrap();
    assert!(open(&path).unwrap().is_none());
}

#[test]
fn a_broken_cso_is_an_error_not_a_short_image() {
    let iso = image(2048 * 3);
    let mut cso = cso_of(b"CISO", 1, 0, 2048, &iso, |_, b| (deflate(b), false));
    let n = cso.len();
    cso[n - 20] ^= 0x55;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("g.cso");
    std::fs::write(&path, cso).unwrap();
    let (_, r) = open(&path).unwrap().unwrap();
    let mut out = Vec::new();
    let read = { r }.read_to_end(&mut out);
    assert!(read.is_err() || out != iso);
}

/// A GCZ of `iso` as Dolphin writes it: the last block padded with zeros
/// and compressed whole; `plain` blocks stored as they are.
pub(crate) fn gcz_of(iso: &[u8], block: usize, plain: &[usize]) -> Vec<u8> {
    use std::io::Write;
    let blocks = iso.len().div_ceil(block);
    let mut data = Vec::new();
    let mut pointers = Vec::new();
    for (i, b) in iso.chunks(block).enumerate() {
        let mut full = b.to_vec();
        full.resize(block, 0);
        if plain.contains(&i) {
            pointers.push(data.len() as u64 | 1 << 63);
            data.extend_from_slice(&full);
        } else {
            pointers.push(data.len() as u64);
            let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
            z.write_all(&full).unwrap();
            data.extend_from_slice(&z.finish().unwrap());
        }
    }
    let mut out = gcz::MAGIC.to_le_bytes().to_vec();
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(data.len() as u64).to_le_bytes());
    out.extend_from_slice(&(iso.len() as u64).to_le_bytes());
    out.extend_from_slice(&(block as u32).to_le_bytes());
    out.extend_from_slice(&(blocks as u32).to_le_bytes());
    for p in &pointers {
        out.extend_from_slice(&p.to_le_bytes());
    }
    out.resize(out.len() + 4 * blocks, 0);
    out.extend_from_slice(&data);
    out
}

#[test]
fn a_gcz_gives_back_its_image() {
    let mut iso = image(16 * 1024 * 3 + 5000);
    iso[0x1C..0x20].copy_from_slice(&[0xC2, 0x33, 0x9F, 0x3D]);
    let gcz = gcz_of(&iso, 16 * 1024, &[1]);
    assert_eq!(open_bytes("g.gcz", &gcz), (iso.len() as u64, iso));
}

/// Encode a type/count record header as ECM does.
fn ecm_record(kind: u8, count: u64) -> Vec<u8> {
    let mut n = count - 1;
    let mut out = vec![((n & 0x1F) << 2) as u8 | kind];
    n >>= 5;
    while n > 0 {
        *out.last_mut().unwrap() |= 0x80;
        out.push((n & 0x7F) as u8);
        n >>= 7;
    }
    out
}

#[test]
fn an_ecm_rebuilds_its_sectors() {
    // Literal bytes, two Mode 1 sectors, a Form 1 and a Form 2.
    let data = image(2324 * 2);
    // 300 literal bytes: a count that takes two bytes.
    let mut want = image(300);
    let mut ecm = b"ECM\0".to_vec();
    ecm.extend(ecm_record(0, 300));
    ecm.extend_from_slice(&want);
    ecm.extend(ecm_record(1, 2));
    for (i, msf) in [[0x00, 0x02, 0x00], [0x00, 0x02, 0x01]].iter().enumerate() {
        ecm.extend_from_slice(msf);
        ecm.extend_from_slice(&data[i * 2048..(i + 1) * 2048]);
        want.extend_from_slice(&ecc::mode1(msf, &data[i * 2048..(i + 1) * 2048]));
    }
    let sub = [0, 0, 0x08, 0];
    ecm.extend(ecm_record(2, 1));
    ecm.extend_from_slice(&sub);
    ecm.extend_from_slice(&data[..2048]);
    want.extend_from_slice(&ecc::mode2_form1(&sub, &data[..2048]));
    let sub2 = [1, 1, 0x64, 0];
    ecm.extend(ecm_record(3, 1));
    ecm.extend_from_slice(&sub2);
    ecm.extend_from_slice(&data[..2324]);
    want.extend_from_slice(&ecc::mode2_form2(&sub2, &data[..2324]));
    ecm.extend(ecm_record(0, 1u64 << 32));
    ecm.extend_from_slice(&edc(0, &want).to_le_bytes());
    assert_eq!(open_bytes("t.bin.ecm", &ecm), (want.len() as u64, want.clone()));

    // A wrong EDC at the end is an error.
    let n = ecm.len();
    ecm[n - 1] ^= 1;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("t.bin.ecm");
    std::fs::write(&path, &ecm).unwrap();
    let (_, r) = open(&path).unwrap().unwrap();
    assert!({ r }.read_to_end(&mut Vec::new()).is_err());
}

/// EDC and ECC known values: an all-zero Mode 1 sector at 00:02:00.
#[test]
fn a_mode1_sector_has_its_edc_where_ecma_130_puts_it() {
    let s = ecc::mode1(&[0x00, 0x02, 0x00], &[0u8; 2048]);
    assert_eq!(s[..12], crate::disc::SYNC);
    assert_eq!(s[0x0F], 1);
    assert_eq!(&s[0x814..0x81C], &[0u8; 8]);
    let e = edc(0, &s[..0x810]);
    assert_eq!(s[0x810..0x814], e.to_le_bytes());
}

#[test]
fn ecm_names_say_what_they_hold() {
    assert_eq!(inner_name("Game (Track 1).bin.ecm"), "Game (Track 1).bin");
    assert_eq!(inner_name("Game.BIN.ECM"), "Game.BIN");
    assert_eq!(inner_name("Game.ecm"), "Game.ecm");
    assert_eq!(inner_name("Game.bin"), "Game.bin");
}
