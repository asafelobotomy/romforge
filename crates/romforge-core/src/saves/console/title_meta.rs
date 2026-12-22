//! A 3DS or Wii U game's name and icon, from the game's own files, for the
//! saves its emulator keeps by title ID ([`super::titles`]). Plain fields
//! only, nothing decrypted:
//!
//! - 3DS (3dbrew: NCCH, ExeFS, SMDH): the NCCH's program ID at 0x118 is
//!   the title ID. When the NCCH says it isn't encrypted (flag 7, bit 2),
//!   its ExeFS (offset at 0x1A0, in 0x200-byte units) holds `icon`, an
//!   SMDH: sixteen titles of 0x200 bytes from 0x08 (a short name of 0x80
//!   UTF-16LE bytes first; English is the second), and the 48 × 48 icon at
//!   0x24C0, RGB565 in 8 × 8 tiles, each in Morton order.
//! - Wii U: a title folder's (or WUA's) `meta/meta.xml` (`title_id`,
//!   `longname_en`) and `meta/iconTex.tga` (128 × 128, 32-bit).

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use super::pixels::Rgba;

/// What the game says about itself.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TitleMeta {
    pub title_id: u64,
    pub name: Option<String>,
    pub icon: Option<Rgba>,
}

const UNIT: u64 = 0x200;

fn at<R: Read + Seek>(f: &mut R, from: u64, len: usize) -> Option<Vec<u8>> {
    let mut b = vec![0u8; len];
    f.seek(SeekFrom::Start(from)).ok()?;
    f.read_exact(&mut b).ok()?;
    Some(b)
}

fn le32(b: &[u8], i: usize) -> Option<u64> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?) as u64)
}

/// A 3DS game file's (`.3ds`, `.cci`, `.cxi`, `.cia`) title ID, name and
/// icon. `None` for anything else, a Z3DS file or an encrypted CIA.
pub fn ctr(path: &Path) -> Option<TitleMeta> {
    ctr_in(&mut std::fs::File::open(path).ok()?)
}

/// [`ctr`] of a file already open.
pub fn ctr_in<R: Read + Seek>(f: &mut R) -> Option<TitleMeta> {
    let head = at(f, 0, 0x200)?;
    let ncch = if head.get(0x100..0x104)? == b"NCSD" {
        le32(&head, 0x120)? * UNIT
    } else if le32(&head, 0)? == 0x2020 && head.get(4..6)? == [0, 0] {
        let align = |n: u64| n.div_ceil(64) * 64;
        align(0x2020) + align(le32(&head, 0x08)?) + align(le32(&head, 0x0C)?) + align(le32(&head, 0x10)?)
    } else {
        0
    };
    let h = at(f, ncch, 0x200)?;
    if h.get(0x100..0x104)? != b"NCCH" {
        return None;
    }
    let title_id = u64::from_le_bytes(h.get(0x118..0x120)?.try_into().ok()?);
    let mut meta = TitleMeta {
        title_id,
        ..TitleMeta::default()
    };
    let plain = h.get(0x188 + 7).is_some_and(|&b| b & 0x04 != 0);
    let exefs = ncch + le32(&h, 0x1A0)? * UNIT;
    if plain && exefs > ncch {
        let smdh = at(f, exefs, 0x200).and_then(|ex| {
            let entry = ex
                .as_chunks::<16>()
                .0
                .iter()
                .take(10)
                .find(|e| e.starts_with(b"icon\0"))?;
            let (off, len) = (le32(entry, 8)?, le32(entry, 12)? as usize);
            at(f, exefs + 0x200 + off, len.min(0x36C0))
        });
        if let Some(s) = smdh.filter(|s| s.starts_with(b"SMDH")) {
            meta.name = smdh_name(&s);
            meta.icon = smdh_icon(&s);
        }
    }
    Some(meta)
}

/// The SMDH's English short name (else the Japanese).
fn smdh_name(s: &[u8]) -> Option<String> {
    [1usize, 0].iter().find_map(|&lang| {
        let raw = s.get(0x08 + lang * 0x200..0x08 + lang * 0x200 + 0x80)?;
        let units: Vec<u16> = raw
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| u16::from_le_bytes(c))
            .take_while(|&u| u != 0)
            .collect();
        let name = String::from_utf16_lossy(&units).trim().replace('\n', " ");
        (!name.is_empty()).then_some(name)
    })
}

/// The SMDH's 48 × 48 icon.
pub fn smdh_icon(s: &[u8]) -> Option<Rgba> {
    const SIZE: u32 = 48;
    let data = s.get(0x24C0..0x24C0 + (SIZE * SIZE * 2) as usize)?;
    let mut img = Rgba::new(SIZE, SIZE);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let tile = (y / 8) * (SIZE / 8) + x / 8;
            let (tx, ty) = (x % 8, y % 8);
            let morton = (tx & 1)
                | ((ty & 1) << 1)
                | ((tx & 2) << 1)
                | ((ty & 2) << 2)
                | ((tx & 4) << 2)
                | ((ty & 4) << 3);
            let i = ((tile * 64 + morton) * 2) as usize;
            let c = u16::from_le_bytes([data[i], data[i + 1]]);
            let (r, g, b) = ((c >> 11) & 31, (c >> 5) & 63, c & 31);
            img.set(
                x,
                y,
                [
                    ((r << 3) | (r >> 2)) as u8,
                    ((g << 2) | (g >> 4)) as u8,
                    ((b << 3) | (b >> 2)) as u8,
                    255,
                ],
            );
        }
    }
    Some(img)
}

/// A Wii U game's title ID, name and icon: from the WUA at `path`, or the
/// title folder `path` is in (its `meta/` beside `code/` and `content/`).
pub fn wiiu(path: &Path) -> Option<TitleMeta> {
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("wua")) {
        let f = std::fs::File::open(path).ok()?;
        let mut wua = crate::wua::Archive::open(std::io::BufReader::new(f))?;
        // The base game's folder (its title ID's high half 00050000).
        let top = wua
            .top_folders()
            .into_iter()
            .find(|t| t.starts_with("00050000"))?;
        let xml = wua.read(&format!("{top}/meta/meta.xml"))?;
        let icon = wua.read(&format!("{top}/meta/iconTex.tga"));
        return wiiu_meta(&xml, icon.as_deref());
    }
    let dir = path
        .ancestors()
        .skip(1)
        .find(|d| d.join("meta/meta.xml").is_file())?;
    let xml = std::fs::read(dir.join("meta/meta.xml")).ok()?;
    let icon = std::fs::read(dir.join("meta/iconTex.tga")).ok();
    wiiu_meta(&xml, icon.as_deref())
}

/// `meta.xml`'s title ID and English name, and the icon.
pub fn wiiu_meta(xml: &[u8], icon: Option<&[u8]>) -> Option<TitleMeta> {
    let text = String::from_utf8_lossy(xml);
    let field = |tag: &str| -> Option<String> {
        let open = text.find(&format!("<{tag}"))?;
        let start = open + text[open..].find('>')? + 1;
        let end = start + text[start..].find(&format!("</{tag}>"))?;
        let v = text[start..end].trim();
        (!v.is_empty()).then(|| v.replace("&amp;", "&").replace('\n', " "))
    };
    let title_id = u64::from_str_radix(&field("title_id")?, 16).ok()?;
    Some(TitleMeta {
        title_id,
        name: field("longname_en"),
        icon: icon.and_then(tga),
    })
}

/// A TGA of 24- or 32-bit colour, plain or run-length (types 2 and 10).
pub fn tga(b: &[u8]) -> Option<Rgba> {
    let kind = *b.get(2)?;
    let w = u16::from_le_bytes([*b.get(12)?, *b.get(13)?]) as u32;
    let h = u16::from_le_bytes([*b.get(14)?, *b.get(15)?]) as u32;
    let bpp = *b.get(16)? as usize / 8;
    let top_down = b.get(17)? & 0x20 != 0;
    if !matches!(kind, 2 | 10) || !matches!(bpp, 3 | 4) || w == 0 || h == 0 || w > 1024 || h > 1024 {
        return None;
    }
    let mut at = 18 + *b.first()? as usize;
    let n = (w * h) as usize;
    let mut px: Vec<[u8; 4]> = Vec::with_capacity(n);
    let read = |at: usize| -> Option<[u8; 4]> {
        let p = b.get(at..at + bpp)?;
        Some([p[2], p[1], p[0], if bpp == 4 { p[3] } else { 255 }])
    };
    while px.len() < n {
        if kind == 2 {
            px.push(read(at)?);
            at += bpp;
            continue;
        }
        let head = *b.get(at)?;
        at += 1;
        let count = (head & 0x7f) as usize + 1;
        if head & 0x80 != 0 {
            let c = read(at)?;
            at += bpp;
            px.extend(std::iter::repeat_n(c, count));
        } else {
            for _ in 0..count {
                px.push(read(at)?);
                at += bpp;
            }
        }
    }
    let mut img = Rgba::new(w, h);
    for (i, c) in px.into_iter().take(n).enumerate() {
        let (x, y) = (i as u32 % w, i as u32 / w);
        img.set(x, if top_down { y } else { h - 1 - y }, c);
    }
    Some(img)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cci_gives_its_title_id_name_and_icon() {
        // NCSD, partition 0 at 0x200 units 1; NCCH there, ExeFS 1 unit in.
        let mut f = vec![0u8; 0x200 + 0x200 + 0x200 + 0x36C0];
        f[0x100..0x104].copy_from_slice(b"NCSD");
        f[0x120..0x124].copy_from_slice(&1u32.to_le_bytes());
        let n = 0x200;
        f[n + 0x100..n + 0x104].copy_from_slice(b"NCCH");
        f[n + 0x118..n + 0x120].copy_from_slice(&0x0004_0000_0005_5D00u64.to_le_bytes());
        f[n + 0x188 + 7] = 0x04;
        f[n + 0x1A0..n + 0x1A4].copy_from_slice(&1u32.to_le_bytes());
        let ex = n + 0x200;
        f[ex..ex + 4].copy_from_slice(b"icon");
        f[ex + 12..ex + 16].copy_from_slice(&0x36C0u32.to_le_bytes());
        let s = ex + 0x200;
        f[s..s + 4].copy_from_slice(b"SMDH");
        for (i, u) in "Pokémon Y".encode_utf16().enumerate() {
            f[s + 0x208 + i * 2..s + 0x208 + i * 2 + 2].copy_from_slice(&u.to_le_bytes());
        }
        // The first tile's pixel 3 (Morton: x 1, y 1) is pure red.
        f[s + 0x24C0 + 6..s + 0x24C0 + 8].copy_from_slice(&0xF800u16.to_le_bytes());
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("y.3ds");
        std::fs::write(&p, &f).unwrap();
        let m = ctr(&p).unwrap();
        assert_eq!(m.title_id, 0x0004_0000_0005_5D00);
        assert_eq!(m.name.as_deref(), Some("Pokémon Y"));
        let icon = m.icon.unwrap();
        let i = ((48 + 1) * 4) as usize;
        assert_eq!(&icon.pixels[i..i + 4], &[255, 0, 0, 255]);
        assert_eq!(&icon.pixels[..4], &[0, 0, 0, 255]);
    }

    #[test]
    fn wii_u_meta_and_a_bottom_up_tga() {
        let xml =
            br#"<?xml version="1.0"?><menu><title_id type="hexBinary" length="8">0005000010101C00</title_id>
            <longname_en type="string" length="512">Mario Kart 8</longname_en></menu>"#;
        // 2 x 1, 32-bit, bottom-up: blue then green.
        let mut t = vec![0u8; 18];
        t[2] = 2;
        t[12] = 2;
        t[14] = 1;
        t[16] = 32;
        t.extend([255, 0, 0, 255, 0, 255, 0, 255]);
        let m = wiiu_meta(xml, Some(&t)).unwrap();
        assert_eq!(m.title_id, 0x0005_0000_1010_1C00);
        assert_eq!(m.name.as_deref(), Some("Mario Kart 8"));
        assert_eq!(m.icon.unwrap().pixels, [0, 0, 255, 255, 0, 255, 0, 255]);
    }
}
