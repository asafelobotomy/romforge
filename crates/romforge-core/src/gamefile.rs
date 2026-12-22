//! The pictures a game carries in its own file: what the console's menu
//! shows for it. Read from the file you have, so they are the game's own
//! and need no network:
//!
//! - PSP: `PSP_GAME/ICON0.PNG` and `PIC1.PNG` (the background) of the disc,
//!   or the same two of a PBP;
//! - PlayStation 3: `PS3_GAME/ICON0.PNG` and `PIC1.PNG` of the disc;
//! - DS: the banner's 32 × 32 icon (GBATEK: its place at 0x68 of the
//!   header, 4-bit tiles at 0x20, 16 colours at 0x220);
//! - 3DS and Wii U: the icon ([`title_meta`]), when the file isn't
//!   encrypted;
//! - GameCube: the 96 × 32 picture of `opening.bnr`.
//!
//! Zips, CHDs and the compressed images romforge reads are read as the
//! image they hold ([`image`]); nothing is unpacked to disk.

use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use rusqlite::{Connection, params};

use crate::Error;
use crate::enrich::ArtKind;
use crate::saves::console::pixels::{self, Rgba};
use crate::saves::console::title_meta;
use crate::systems::{self, System};

mod image;
pub(crate) use image::Forward;
#[cfg(test)]
mod tests;

/// The source such a picture is kept under.
pub const SOURCE: &str = "gamefile";

/// The largest picture read (PlayStation 3 backgrounds are 1920 × 1080).
const MAX_PICTURE: u64 = 16 << 20;

/// The most of a disc's directory read.
const MAX_DIR: u64 = 1 << 20;

type Pictures = Vec<(ArtKind, Vec<u8>)>;

/// How a system's games carry their pictures.
#[derive(Clone, Copy)]
enum Form {
    Psp,
    Ps3,
    Nds,
    Ctr,
    WiiU,
    GameCube,
}

const FORMS: &[(&str, Form)] = &[
    (systems::key!("PSP"), Form::Psp),
    (systems::key!("PlayStation 3"), Form::Ps3),
    (systems::key!("Nintendo DS"), Form::Nds),
    (systems::key!("Nintendo 3DS"), Form::Ctr),
    (systems::key!("Wii U"), Form::WiiU),
    (systems::key!("GameCube"), Form::GameCube),
];

fn form(system: &System) -> Option<Form> {
    FORMS.iter().find(|(k, _)| *k == system.key).map(|(_, f)| *f)
}

/// The kinds of picture `system`'s games carry.
pub fn kinds(system: &System) -> &'static [ArtKind] {
    match form(system) {
        Some(Form::Psp | Form::Ps3) => &[ArtKind::Icon, ArtKind::Hero],
        Some(_) => &[ArtKind::Icon],
        None => &[],
    }
}

/// What a kept picture's address says (there is no web address).
pub fn url(kind: ArtKind) -> String {
    format!("{SOURCE}:{}", kind.as_str())
}

/// The files of a game (path, member of an archive), matched by hash or
/// named by you, the biggest first.
pub fn files(conn: &Connection, system_id: i64, title: &str) -> Result<Vec<(PathBuf, String)>, Error> {
    let mut stmt = conn.prepare_cached(concat!(
        "SELECT f.path, f.member, f.size FROM files f
           JOIN matches m ON m.file_id = f.file_id AND m.via IN ",
        crate::report::strong!(),
        " JOIN roms r ON r.rom_id = m.rom_id JOIN games g ON g.game_id = r.game_id
           JOIN dats d ON d.dat_id = g.dat_id
          WHERE d.system_id = ?1 AND g.name = ?2 AND f.status IN ",
        crate::report::holding!(),
        " UNION
         SELECT f.path, f.member, f.size FROM files f
           JOIN manual_ids mi ON mi.sha1 = f.sha1 AND mi.size = f.size
          WHERE mi.system_id = ?1 AND mi.title = ?2
         ORDER BY 3 DESC, 1, 2"
    ))?;
    let rows = stmt.query_map(params![system_id, title], |r| {
        Ok((PathBuf::from(r.get::<_, String>(0)?), r.get(1)?))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The pictures in the first of `files` that has any. `Err` when none
/// could be opened (a drive that is away): not an answer.
pub fn pictures(system: &System, files: &[(PathBuf, String)]) -> io::Result<Pictures> {
    let Some(form) = form(system) else {
        return Ok(Vec::new());
    };
    let mut away = None;
    let mut answered = false;
    for (path, member) in files {
        match in_file(form, path, member) {
            Ok(p) if !p.is_empty() => return Ok(p),
            Ok(_) => answered = true,
            // The file is there, but isn't one that can be read.
            Err(_) if path.is_file() => answered = true,
            Err(e) => away = Some(e),
        }
    }
    match away {
        Some(e) if !answered => Err(e),
        _ => Ok(Vec::new()),
    }
}

fn in_file(form: Form, path: &Path, member: &str) -> io::Result<Pictures> {
    let icon = |i: Option<Rgba>| -> Pictures {
        i.and_then(|i| i.png())
            .map(|p| (ArtKind::Icon, p))
            .into_iter()
            .collect()
    };
    if let Form::WiiU = form {
        std::fs::metadata(path)?;
        return Ok(icon(title_meta::wiiu(path).and_then(|m| m.icon)));
    }
    let mut img = image::Image::open(path, member)?;
    Ok(match form {
        Form::Psp => match pbp(&mut img)? {
            Some(p) => p,
            None => disc(&mut img, "PSP_GAME")?,
        },
        Form::Ps3 => disc(&mut img, "PS3_GAME")?,
        Form::Nds => icon(nds(&mut img)?),
        Form::Ctr => icon(title_meta::ctr_in(&mut img).and_then(|m| m.icon)),
        Form::GameCube => icon(gamecube(&mut img)?),
        Form::WiiU => Vec::new(),
    })
}

fn at<R: Read + Seek>(r: &mut R, from: u64, len: u64) -> io::Result<Vec<u8>> {
    r.seek(SeekFrom::Start(from))?;
    let mut b = Vec::new();
    r.take(len).read_to_end(&mut b)?;
    if b.len() as u64 != len {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(b)
}

fn le32(b: &[u8], i: usize) -> u64 {
    b.get(i..i + 4)
        .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as u64)
}

fn be32(b: &[u8], i: usize) -> u64 {
    b.get(i..i + 4)
        .map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as u64)
}

/// A PNG `len` bytes long at `from`; an encrypted or missing one is none.
fn png<R: Read + Seek>(r: &mut R, from: u64, len: u64) -> Option<Vec<u8>> {
    if len == 0 || len > MAX_PICTURE {
        return None;
    }
    at(r, from, len).ok().filter(|b| b.starts_with(b"\x89PNG"))
}

/// A PBP's pictures (`None`: not a PBP). Its header has eight offsets from
/// 8: `PARAM.SFO`, `ICON0.PNG`, `ICON1.PMF`, `PIC0.PNG`, `PIC1.PNG`…
fn pbp<R: Read + Seek>(r: &mut R) -> io::Result<Option<Pictures>> {
    let h = at(r, 0, 0x28)?;
    if !h.starts_with(b"\0PBP") {
        return Ok(None);
    }
    let mut out = Vec::new();
    for (kind, n) in [(ArtKind::Icon, 1), (ArtKind::Hero, 4)] {
        let (from, to) = (le32(&h, 8 + n * 4), le32(&h, 12 + n * 4));
        if let Some(p) = png(r, from, to.saturating_sub(from)) {
            out.push((kind, p));
        }
    }
    Ok(Some(out))
}

/// `ICON0.PNG` and `PIC1.PNG` in a disc's `folder` (ISO 9660, plain
/// 2048-byte sectors).
fn disc<R: Read + Seek>(r: &mut R, folder: &str) -> io::Result<Pictures> {
    let pvd = at(r, 16 * 2048, 2048)?;
    if pvd[0] != 1 || &pvd[1..6] != b"CD001" {
        return Ok(Vec::new());
    }
    let root = entries(r, le32(&pvd, 158), le32(&pvd, 166))?;
    let Some((_, lba, len)) = root.into_iter().find(|(n, ..)| n.eq_ignore_ascii_case(folder)) else {
        return Ok(Vec::new());
    };
    let inside = entries(r, lba, len)?;
    let mut out = Vec::new();
    for (kind, name) in [(ArtKind::Icon, "ICON0.PNG"), (ArtKind::Hero, "PIC1.PNG")] {
        let found = inside.iter().find(|(n, ..)| n.eq_ignore_ascii_case(name));
        if let Some(p) = found.and_then(|(_, lba, len)| png(r, lba * 2048, *len)) {
            out.push((kind, p));
        }
    }
    Ok(out)
}

/// A directory's entries: (name without `;1`, first sector, bytes).
fn entries<R: Read + Seek>(r: &mut R, lba: u64, len: u64) -> io::Result<Vec<(String, u64, u64)>> {
    let dir = at(r, lba * 2048, len.min(MAX_DIR))?;
    let mut out = Vec::new();
    // Records don't cross sectors; a zero length ends a sector's.
    for sector in dir.chunks(2048) {
        let mut i = 0;
        while let Some(&n) = sector.get(i).filter(|n| **n > 33) {
            let Some(rec) = sector.get(i..i + n as usize) else {
                break;
            };
            i += n as usize;
            if let Some(name) = rec.get(33..33 + rec[32] as usize) {
                let name = name.split(|&b| b == b';').next().unwrap_or(name);
                let name = String::from_utf8_lossy(name).into_owned();
                out.push((name, le32(rec, 2), le32(rec, 10)));
            }
        }
    }
    Ok(out)
}

/// A DS card's icon: 4 × 4 tiles of 8 × 8 pixels, 4 bits each (low nibble
/// first), colour 0 see-through.
fn nds<R: Read + Seek>(r: &mut R) -> io::Result<Option<Rgba>> {
    let banner = le32(&at(r, 0, 0x200)?, 0x68);
    if banner < 0x200 {
        return Ok(None);
    }
    let b = at(r, banner, 0x240)?;
    // Its version: 1 to 3, or 0x103 (DSi).
    if !matches!(u16::from_le_bytes([b[0], b[1]]), 1..=3 | 0x103) {
        return Ok(None);
    }
    let mut out = Rgba::new(32, 32);
    for y in 0..32u32 {
        for x in 0..32u32 {
            let tile = (y / 8) * 4 + x / 8;
            let i = 0x20 + (tile * 32 + (y % 8) * 4 + (x % 8) / 2) as usize;
            let c = if x % 2 == 0 { b[i] & 0xf } else { b[i] >> 4 } as usize;
            if c > 0 {
                let c = u16::from_le_bytes([b[0x220 + c * 2], b[0x221 + c * 2]]);
                // Black is a colour here, not see-through.
                out.set(x, y, pixels::bgr555(c | 0x8000));
            }
        }
    }
    Ok(Some(out))
}

/// The picture of a GameCube disc's `opening.bnr`, found through the file
/// table (its place and size at 0x424): 12 bytes per entry (a folder flag
/// and the name's place, the file's place, its size), the names after them.
fn gamecube<R: Read + Seek>(r: &mut R) -> io::Result<Option<Rgba>> {
    let h = at(r, 0, 0x440)?;
    if h[0x1C..0x20] != [0xC2, 0x33, 0x9F, 0x3D] {
        return Ok(None);
    }
    let (from, len) = (be32(&h, 0x424), be32(&h, 0x428));
    let fst = at(r, from, len.min(MAX_PICTURE))?;
    let names = be32(&fst, 8) as usize * 12;
    let bnr = fst
        .get(12..names)
        .unwrap_or_default()
        .as_chunks::<12>()
        .0
        .iter()
        .find(|e| {
            let name = names + (be32(*e, 0) & 0xFF_FFFF) as usize;
            e[0] == 0
                && fst.get(name..).is_some_and(|n| {
                    n.len() > 11 && n[..11].eq_ignore_ascii_case(b"opening.bnr") && n[11] == 0
                })
        });
    let Some(e) = bnr else { return Ok(None) };
    let b = at(r, be32(e, 4), 0x1820)?;
    if !matches!(&b[..4], b"BNR1" | b"BNR2") {
        return Ok(None);
    }
    Ok(pixels::rgb5a3_tiled(&b[0x20..], 96, 32))
}
