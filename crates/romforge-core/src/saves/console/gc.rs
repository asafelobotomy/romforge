//! GameCube saves: Dolphin's GCI folders (`Saves/GameCube/<region>/`, a
//! `.gci` per save: its 64-byte directory entry, then its blocks) and raw
//! cards (`MemoryCardA.<region>.raw`, read in [`raw`]). The entry names
//! the game (game code and maker), the save's file name, when it was
//! written, where its banner (96 × 32), icon frames (32 × 32, up to 8, each
//! with its own speed) and two-line comment are in its data.

use std::path::Path;

use super::pixels::{self, PALETTE_LEN, Rgba};
use super::{Card, Entry, Icon, mtime, sorted, text};

pub mod raw;
pub mod write;

/// A directory entry's (and a GCI header's) size.
pub const ENTRY: usize = 0x40;
/// A block's size.
pub const BLOCK: usize = 0x2000;
/// Blocks Dolphin gives a GCI folder (a 2043-block card, its largest).
pub const FOLDER_BLOCKS: u16 = 2043;
/// 2000-01-01 in seconds since 1970: the card's clock starts there.
const Y2K: u64 = 946_684_800;

fn be16(b: &[u8], i: usize) -> u16 {
    u16::from_be_bytes([b[i], b[i + 1]])
}

fn be32(b: &[u8], i: usize) -> u32 {
    u32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

/// One save: its directory entry and its data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gci<'a> {
    pub entry: &'a [u8],
    pub data: &'a [u8],
}

/// What a save shows.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Shown {
    /// Game code and maker (`GALE01`).
    pub code: String,
    pub file_name: String,
    pub title: String,
    pub subtitle: String,
    pub blocks: u16,
    /// Seconds since 1970.
    pub modified: u64,
    pub banner: Option<Rgba>,
    pub icon: Vec<(Rgba, u32)>,
}

impl<'a> Gci<'a> {
    /// A `.gci` file's bytes, if they are one (its blocks all there).
    pub fn read(bytes: &'a [u8]) -> Option<Gci<'a>> {
        let entry = bytes.get(..ENTRY)?;
        let blocks = be16(entry, 0x38) as usize;
        let data = bytes.get(ENTRY..)?;
        (blocks > 0 && data.len() == blocks * BLOCK).then_some(Gci { entry, data })
    }

    /// Game code and maker, and the save's own name: no two saves on a
    /// card share them.
    pub fn key(&self) -> (&[u8], &[u8]) {
        (&self.entry[..6], &self.entry[8..0x28])
    }

    /// The file name Dolphin gives it in a GCI folder
    /// (`01-GALE-SuperSmashBros0110290334.gci`).
    pub fn dolphin_name(&self) -> String {
        let clean = |b: &[u8]| -> String {
            text::latin(b)
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || " ._-()".contains(c) {
                        c
                    } else {
                        '_'
                    }
                })
                .collect()
        };
        format!(
            "{}-{}-{}.gci",
            clean(&self.entry[4..6]),
            clean(&self.entry[..4]),
            clean(&self.entry[8..0x28])
        )
    }

    /// Its whole `.gci` file.
    pub fn file(&self) -> Vec<u8> {
        [self.entry, self.data].concat()
    }

    pub fn shown(&self) -> Shown {
        let e = self.entry;
        let japanese = e[3] == b'J';
        let decode = |b: &[u8]| {
            if japanese {
                text::shift_jis(b)
            } else {
                text::latin(b)
            }
        };
        let comment = be32(e, 0x3c) as usize;
        let line = |at: usize| self.data.get(at..at + 32).map(decode).unwrap_or_default();
        let (banner, icon) = self.images();
        Shown {
            code: text::latin(&e[..6]),
            file_name: text::latin(&e[8..0x28]),
            title: line(comment),
            subtitle: line(comment + 32),
            blocks: be16(e, 0x38),
            modified: be32(e, 0x28) as u64 + Y2K,
            banner,
            icon,
        }
    }

    /// The banner and the icon's frames (each with how long it shows).
    fn images(&self) -> (Option<Rgba>, Vec<(Rgba, u32)>) {
        let e = self.entry;
        let d = self.data;
        let mut at = be32(e, 0x2c) as usize;
        let banner = match e[7] & 3 {
            1 => {
                let b = d
                    .get(at..)
                    .and_then(|s| pixels::ci8_tiled(s, s.get(pixels::ci8_len(96, 32)..)?, 96, 32));
                at += pixels::ci8_len(96, 32) + PALETTE_LEN;
                b
            }
            2 => {
                let b = d.get(at..).and_then(|s| pixels::rgb5a3_tiled(s, 96, 32));
                at += pixels::rgb5a3_len(96, 32);
                b
            }
            _ => None,
        };
        let formats = be16(e, 0x30);
        let speeds = be16(e, 0x32);
        let fmt = |i: usize| (formats >> (2 * i)) & 3;
        // Where each icon's data starts; the shared palette follows them all.
        let mut starts = [0usize; 8];
        for (i, s) in starts.iter_mut().enumerate() {
            *s = at;
            at += match fmt(i) {
                1 => pixels::ci8_len(32, 32),
                2 => pixels::rgb5a3_len(32, 32),
                3 => pixels::ci8_len(32, 32) + PALETTE_LEN,
                _ => 0,
            };
        }
        let shared = d.get(at..);
        let mut frames = Vec::new();
        for (i, &s) in starts.iter().enumerate() {
            let speed = u32::from((speeds >> (2 * i)) & 3);
            if speed == 0 {
                break;
            }
            let Some(px) = d.get(s..) else { break };
            let img = match fmt(i) {
                1 => shared.and_then(|p| pixels::ci8_tiled(px, p, 32, 32)),
                2 => pixels::rgb5a3_tiled(px, 32, 32),
                3 => px
                    .get(pixels::ci8_len(32, 32)..)
                    .and_then(|p| pixels::ci8_tiled(px, p, 32, 32)),
                _ => None,
            };
            // Speed 1, 2 or 3: 4, 8 or 12 frames at 60 a second.
            if let Some(img) = img {
                frames.push((img, speed * 4 * 1000 / 60));
            }
        }
        (banner, frames)
    }
}

/// A GameCube save as the page shows it.
pub fn entry(id: String, gci: &Gci, path: &Path, size: u64) -> Entry {
    let s = gci.shown();
    Entry {
        id,
        title: if s.title.is_empty() {
            s.file_name.clone()
        } else {
            s.title
        },
        subtitle: s.subtitle,
        detail: s.file_name,
        serial: Some(s.code),
        blocks: s.blocks,
        size,
        modified: s.modified,
        icon: Icon {
            ms: s.icon.iter().map(|(_, ms)| *ms).collect(),
            frames: s.icon.iter().filter_map(|(i, _)| i.data_url()).collect(),
        },
        banner: s.banner.as_ref().and_then(Rgba::data_url),
        path: path.to_path_buf(),
        ..Entry::default()
    }
}

/// The GameCube cards in `dir` (`Saves/GameCube/`): each region folder of
/// GCIs, and each raw card.
pub fn cards(dir: &Path) -> Vec<Card> {
    let mut out = Vec::new();
    for e in sorted(dir) {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if p.is_dir() && !matches!(name.as_str(), "backup" | "states") {
            out.push(folder(&p, &name));
        } else if name.to_ascii_lowercase().ends_with(".raw")
            && let Ok(bytes) = std::fs::read(&p)
            && let Some(card) = raw::Raw::read(&bytes)
        {
            out.push(card.card(&p, &name));
        }
    }
    out
}

/// A GCI folder as a card.
pub fn folder(dir: &Path, name: &str) -> Card {
    let mut entries = Vec::new();
    for e in sorted(dir) {
        let p = e.path();
        let file = e.file_name().to_string_lossy().into_owned();
        if !file.to_ascii_lowercase().ends_with(".gci") {
            continue;
        }
        let Ok(bytes) = std::fs::read(&p) else { continue };
        if let Some(gci) = Gci::read(&bytes) {
            let mut en = entry(file, &gci, &p, bytes.len() as u64);
            if en.modified == Y2K {
                en.modified = mtime(&p);
            }
            entries.push(en);
        }
    }
    let used: u16 = entries.iter().map(|e| e.blocks).sum();
    Card {
        name: format!("{name} (folder)"),
        path: dir.to_path_buf(),
        editable: true,
        note: None,
        blocks: FOLDER_BLOCKS,
        free: FOLDER_BLOCKS.saturating_sub(used),
        entries,
    }
}

#[cfg(test)]
pub(crate) mod tests;
