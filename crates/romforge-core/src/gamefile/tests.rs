use std::io::Write;

use super::*;
use crate::plain::tests::cso_of;

const ICON: &[u8] = b"\x89PNG icon";
const BACK: &[u8] = b"\x89PNG background";

fn dir_record(name: &str, lba: u32, len: u32) -> Vec<u8> {
    let mut r = vec![0u8; 33 + name.len() + (name.len() + 1) % 2];
    r[0] = r.len() as u8;
    r[2..6].copy_from_slice(&lba.to_le_bytes());
    r[10..14].copy_from_slice(&len.to_le_bytes());
    r[32] = name.len() as u8;
    r[33..33 + name.len()].copy_from_slice(name.as_bytes());
    r
}

/// A disc with `folder` holding the two pictures; the background far in.
fn iso(folder: &str) -> Vec<u8> {
    let mut d = vec![0u8; 400 * 2048];
    let put = |d: &mut Vec<u8>, lba: usize, b: &[u8]| d[lba * 2048..lba * 2048 + b.len()].copy_from_slice(b);
    let mut pvd = vec![0u8; 2048];
    pvd[0] = 1;
    pvd[1..6].copy_from_slice(b"CD001");
    let root = dir_record("\0", 20, 2048);
    pvd[156..156 + root.len()].copy_from_slice(&root);
    put(&mut d, 16, &pvd);
    put(
        &mut d,
        20,
        &[dir_record("UMD_DATA.BIN;1", 30, 4), dir_record(folder, 21, 2048)].concat(),
    );
    let inside = [
        dir_record("ICON0.PNG;1", 390, ICON.len() as u32),
        dir_record("PIC1.PNG;1", 40, BACK.len() as u32),
    ];
    put(&mut d, 21, &inside.concat());
    // The background lies before the icon, so reading goes back.
    put(&mut d, 390, ICON);
    put(&mut d, 40, BACK);
    d
}

fn read(key: &str, name: &str, member: &str, data: &[u8]) -> Pictures {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(name);
    std::fs::write(&path, data).unwrap();
    pictures(systems::by_key(key).unwrap(), &[(path, member.to_owned())]).unwrap()
}

fn both() -> Pictures {
    vec![(ArtKind::Icon, ICON.to_vec()), (ArtKind::Hero, BACK.to_vec())]
}

fn zip(member: &str, data: &[u8], how: zip::CompressionMethod) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default().compression_method(how);
    z.start_file(member, o).unwrap();
    z.write_all(data).unwrap();
    z.finish().unwrap().into_inner()
}

#[test]
fn a_disc_gives_its_icon_and_background() {
    assert_eq!(read("PSP", "g.iso", "", &iso("PSP_GAME")), both());
    assert_eq!(read("PlayStation 3", "g.iso", "", &iso("PS3_GAME")), both());
    assert!(read("PSP", "g.iso", "", &iso("OTHER")).is_empty());
    // An encrypted picture isn't one.
    let mut locked = iso("PS3_GAME");
    locked[390 * 2048] = 7;
    assert_eq!(read("PlayStation 3", "g.iso", "", &locked), both()[1..]);
}

#[test]
fn compressed_discs_are_read_as_the_disc_they_hold() {
    let iso = iso("PSP_GAME");
    let deflate = |b: &[u8]| {
        let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        e.write_all(b).unwrap();
        e.finish().unwrap()
    };
    let cso = cso_of(b"CISO", 1, 0, 2048, &iso, |_, b| (deflate(b), false));
    assert_eq!(read("PSP", "g.cso", "", &cso), both());
    for how in [zip::CompressionMethod::Stored, zip::CompressionMethod::Deflated] {
        assert_eq!(
            read("PSP", "g.zip", "a/g.iso", &zip("a/g.iso", &iso, how)),
            both()
        );
    }
    use chd::write::{ChdWriteOptions, ChdWriter};
    let opts = ChdWriteOptions::dvd()
        .logical_bytes(iso.len() as u64)
        .hunk_bytes(2048);
    let mut w = ChdWriter::new(std::io::Cursor::new(Vec::new()), opts).unwrap();
    for h in iso.chunks(2048) {
        w.write_hunk(h).unwrap();
    }
    let chd = w.finish().unwrap().into_inner();
    assert_eq!(read("PSP", "g.chd", "", &chd), both());
}

#[test]
fn a_pbp_gives_the_same_two() {
    let mut p = b"\0PBP\0\0\x01\0".to_vec();
    let (i, b) = (0x28 + 4, 0x28 + 4 + ICON.len());
    let end = b + BACK.len();
    for at in [0x28, i, b, b, b, end, end, end] {
        p.extend((at as u32).to_le_bytes());
    }
    p.extend(b"\0PSF");
    p.extend(ICON);
    p.extend(BACK);
    assert_eq!(read("PSP", "EBOOT.PBP", "", &p), both());
}

fn pixels(p: &Pictures) -> ::image::RgbaImage {
    assert_eq!(p[0].0, ArtKind::Icon);
    ::image::load_from_memory(&p[0].1).unwrap().to_rgba8()
}

#[test]
fn a_ds_card_gives_its_banner_s_icon() {
    let mut d = vec![0u8; 0x2000];
    d[0x68..0x6C].copy_from_slice(&0x1000u32.to_le_bytes());
    d[0x1000] = 1;
    // Tile 1 (x 8 to 15), row 0: pixel 8 colour 1, pixel 9 colour 2.
    d[0x1000 + 0x20 + 32] = 0x21;
    d[0x1000 + 0x222..0x1000 + 0x224].copy_from_slice(&0x001Fu16.to_le_bytes());
    let icon = pixels(&read(
        "Nintendo DS",
        "g.zip",
        "g.nds",
        &zip("g.nds", &d, zip::CompressionMethod::Deflated),
    ));
    assert_eq!(icon.dimensions(), (32, 32));
    assert_eq!(icon.get_pixel(8, 0).0, [255, 0, 0, 255]);
    assert_eq!(icon.get_pixel(9, 0).0, [0, 0, 0, 255], "black is a colour");
    assert_eq!(icon.get_pixel(0, 0).0, [0; 4], "colour 0 is see-through");
    d[0x1000] = 9;
    assert!(read("Nintendo DS", "g.nds", "", &d).is_empty(), "no such version");
}

#[test]
fn a_gamecube_disc_gives_its_banner() {
    let mut d = vec![0u8; 3 << 20];
    d[..6].copy_from_slice(b"GALE01");
    let put = |d: &mut Vec<u8>, at: usize, v: u32| d[at..at + 4].copy_from_slice(&v.to_be_bytes());
    put(&mut d, 0x1C, 0xC233_9F3D);
    put(&mut d, 0x420, 0x10000);
    let (fst, bnr) = (0x20_0000usize, 0x10_0000usize);
    let names = b"\0a.bin\0opening.bnr\0";
    put(&mut d, 0x424, fst as u32);
    put(&mut d, 0x428, 36 + names.len() as u32);
    d[fst] = 1;
    put(&mut d, fst + 8, 3);
    put(&mut d, fst + 12, 1);
    put(&mut d, fst + 24, 7);
    put(&mut d, fst + 28, bnr as u32);
    put(&mut d, fst + 32, 0x1960);
    d[fst + 36..fst + 36 + names.len()].copy_from_slice(names);
    d[bnr..bnr + 4].copy_from_slice(b"BNR1");
    d[bnr + 0x20..bnr + 0x22].copy_from_slice(&0xFC00u16.to_be_bytes());
    let check = |p: Pictures| {
        let banner = pixels(&p);
        assert_eq!(banner.dimensions(), (96, 32));
        assert_eq!(banner.get_pixel(0, 0).0, [255, 0, 0, 255]);
    };
    check(read("GameCube", "g.iso", "", &d));
    let mut rvz = std::io::Cursor::new(Vec::new());
    crate::rvz::write::write(|| Ok(&d[..]), d.len() as u64, 2, &mut rvz).unwrap();
    check(read("GameCube", "g.rvz", "", &rvz.into_inner()));
}

/// A drive that is away gives no answer; a file that can't be read gives
/// "no pictures".
#[test]
fn an_absent_file_is_not_an_answer() {
    let psp = systems::by_key("PSP").unwrap();
    assert!(pictures(psp, &[("/nowhere/g.iso".into(), String::new())]).is_err());
    assert!(read("PSP", "g.iso", "", b"short").is_empty());
    assert!(kinds(systems::by_key("SNES").unwrap()).is_empty());
}
