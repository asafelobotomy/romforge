//! Dreamcast VMUs (Flycast's `vmu_save_A1.bin`): 128 KiB, 256 blocks of
//! 512 bytes. The root block (255) names the FAT and the directory (which
//! runs downward from its first block); each file's VMS header holds its
//! descriptions (Shift-JIS), its 32 × 32 icon of 16 colours (ARGB4444)
//! and how many frames it animates, as the VMU file manager showed them.
//! Read-only.

use std::path::Path;

use super::pixels::{self, Rgba};
use super::{Card, Entry, Icon, mtime, sorted, text};

pub const SIZE: usize = 128 * 1024;
const BLOCK: usize = 512;

fn le16(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

/// One file on a VMU.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub name: String,
    /// A game (a mini-game for the VMU) rather than save data.
    pub game: bool,
    pub blocks: u16,
    pub title: String,
    pub subtitle: String,
    pub icon: Vec<Rgba>,
    /// Each frame's time, in milliseconds.
    pub ms: u32,
    /// Seconds since 1970 (0 when unknown).
    pub created: u64,
}

fn bcd(b: u8) -> i64 {
    ((b >> 4) * 10 + (b & 0xf)) as i64
}

/// A BCD time (century, year, month, day, hour, minute, second), taken
/// as UTC.
fn when(b: &[u8]) -> u64 {
    let (y, mo, d) = (bcd(b[0]) * 100 + bcd(b[1]), bcd(b[2]), bcd(b[3]));
    if !(1..=12).contains(&mo) || d == 0 || y < 1970 {
        return 0;
    }
    let (y2, m2) = if mo <= 2 { (y - 1, mo + 9) } else { (y, mo - 3) };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + (153 * m2 + 2) / 5 + d - 1;
    let days = era * 146_097 + doe - 719_468;
    (days * 86_400 + bcd(b[4]) * 3600 + bcd(b[5]) * 60 + bcd(b[6])).max(0) as u64
}

/// The files on a VMU image, if these bytes are one.
pub fn files(b: &[u8]) -> Option<Vec<File>> {
    if b.len() != SIZE {
        return None;
    }
    let root = &b[255 * BLOCK..];
    if root[..16] != [0x55; 16] {
        return None;
    }
    let (fat_at, dir_at, dir_len) = (
        le16(root, 0x46) as usize,
        le16(root, 0x4a) as usize,
        le16(root, 0x4c) as usize,
    );
    if fat_at > 255 || dir_at > 255 || dir_len > dir_at {
        return None;
    }
    let fat = &b[fat_at * BLOCK..(fat_at + 1) * BLOCK];
    let block = |n: usize| b.get(n * BLOCK..(n + 1) * BLOCK);
    let mut out = Vec::new();
    for d in 0..dir_len {
        let Some(dir) = block(dir_at - d) else { break };
        for e in dir.chunks(32) {
            if !matches!(e[0], 0x33 | 0xcc) {
                continue;
            }
            let first = le16(e, 2) as usize;
            let offset = le16(e, 0x1a) as usize;
            // The header is the `offset`th block of the file.
            let mut at = first;
            for _ in 0..offset {
                at = le16(fat, at * 2) as usize;
            }
            let Some(h) = block(at) else { continue };
            let mut palette = [[0u8; 4]; 16];
            for (i, c) in palette.iter_mut().enumerate() {
                *c = pixels::argb4444(le16(h, 0x60 + i * 2));
            }
            let frames = (le16(h, 0x40) as usize).min(3);
            // The icons may run into the next block.
            let mut data = h.to_vec();
            let next = le16(fat, at * 2) as usize;
            if let Some(n) = block(next) {
                data.extend_from_slice(n);
            }
            let icon = (0..frames)
                .filter_map(|i| pixels::vmu_icon(data.get(0x80 + i * 512..)?, &palette))
                .collect();
            out.push(File {
                name: text::latin(&e[4..16]),
                game: e[0] == 0xcc,
                blocks: le16(e, 0x18),
                title: text::shift_jis(&h[..16]),
                subtitle: text::shift_jis(&h[0x10..0x30]),
                icon,
                ms: (le16(h, 0x42).max(1) as u32) * 1000 / 30,
                created: when(&e[0x10..0x18]),
            });
        }
    }
    Some(out)
}

/// The VMUs in `dir` (`Saves/Dreamcast/`).
pub fn cards(dir: &Path) -> Vec<Card> {
    let mut out = Vec::new();
    for e in sorted(dir) {
        let p = e.path();
        if e.metadata()
            .ok()
            .is_none_or(|m| !m.is_file() || m.len() != SIZE as u64)
        {
            continue;
        }
        let Some(files) = std::fs::read(&p).ok().as_deref().and_then(files) else {
            continue;
        };
        let used: u16 = files.iter().map(|f| f.blocks).sum();
        let entries = files
            .into_iter()
            .map(|f| Entry {
                id: f.name.clone(),
                title: if f.title.is_empty() {
                    f.name.clone()
                } else {
                    f.title
                },
                subtitle: f.subtitle,
                detail: if f.game {
                    format!("{} (VMU game)", f.name)
                } else {
                    f.name
                },
                blocks: f.blocks,
                size: f.blocks as u64 * BLOCK as u64,
                modified: if f.created > 0 { f.created } else { mtime(&p) },
                icon: Icon {
                    ms: vec![f.ms; f.icon.len()],
                    frames: f.icon.iter().filter_map(Rgba::data_url).collect(),
                },
                path: p.clone(),
                ..Entry::default()
            })
            .collect();
        out.push(Card {
            name: e.file_name().to_string_lossy().into_owned(),
            path: p.clone(),
            editable: false,
            note: None,
            blocks: 200,
            free: 200u16.saturating_sub(used),
            entries,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vmu_lists_its_files_with_their_icons() {
        let mut b = vec![0u8; SIZE];
        let root = 255 * BLOCK;
        b[root..root + 16].fill(0x55);
        b[root + 0x46..root + 0x48].copy_from_slice(&254u16.to_le_bytes());
        b[root + 0x4a..root + 0x4c].copy_from_slice(&253u16.to_le_bytes());
        b[root + 0x4c..root + 0x4e].copy_from_slice(&13u16.to_le_bytes());
        // A 2-block save at blocks 199 and 198.
        let fat = 254 * BLOCK;
        b[fat + 199 * 2..fat + 199 * 2 + 2].copy_from_slice(&198u16.to_le_bytes());
        b[fat + 198 * 2..fat + 198 * 2 + 2].copy_from_slice(&0xfffau16.to_le_bytes());
        let dir = 253 * BLOCK;
        b[dir] = 0x33;
        b[dir + 2..dir + 4].copy_from_slice(&199u16.to_le_bytes());
        b[dir + 4..dir + 16].copy_from_slice(b"SONIC2___SYS");
        b[dir + 0x10..dir + 0x18].copy_from_slice(&[0x20, 0x01, 0x12, 0x25, 0x10, 0x30, 0x00, 0x02]);
        b[dir + 0x18..dir + 0x1a].copy_from_slice(&2u16.to_le_bytes());
        let h = 199 * BLOCK;
        b[h..h + 6].copy_from_slice(b"SONIC2");
        b[h + 0x10..h + 0x1a].copy_from_slice(b"SYSTEMFILE");
        b[h + 0x40..h + 0x42].copy_from_slice(&1u16.to_le_bytes());
        b[h + 0x62..h + 0x64].copy_from_slice(&0xff00u16.to_le_bytes()); // colour 1: red
        b[h + 0x80] = 0x10; // pixel (0, 0): colour 1
        let f = files(&b).unwrap();
        assert_eq!(f.len(), 1);
        assert_eq!(
            (f[0].title.as_str(), f[0].subtitle.as_str(), f[0].name.as_str()),
            ("SONIC2", "SYSTEMFILE", "SONIC2___SYS")
        );
        assert_eq!(f[0].blocks, 2);
        assert_eq!(&f[0].icon[0].pixels[..4], &[255, 0, 0, 255]);
        assert_eq!(f[0].created, 1_009_276_200);
        assert!(files(&[0u8; 100]).is_none());
    }
}
