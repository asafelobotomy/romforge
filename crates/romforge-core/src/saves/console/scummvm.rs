//! ScummVM's saves (`Saves/ScummVM/`), shown as its Load dialog lists
//! them: one card a game (the target the file is named by), each slot's
//! description, date, play time and screenshot. Read in ScummVM's source
//! (`engines/metaengine.cpp`, `graphics/thumbnail.cpp`,
//! `engines/scumm/saveload.cpp`):
//!
//! - names: `<target>.s##` or, for engines with simple names,
//!   `<target>.###`;
//! - most engines end the file with the extended header: `SVMCR\0`, a
//!   version, the date (day << 24 | month << 16 | year) and time
//!   (hour << 8 | minute), the play time (ms), the description (a byte's
//!   length, then the text), the autosave flag (version 4 on), the
//!   thumbnail, then a u32 naming where the header starts;
//! - SCUMM games start with `SCVM`, a size, a version and a 32-byte name,
//!   then the thumbnail (version 52 on) and `INFO` (date and time, as
//!   above, big-endian);
//! - a thumbnail: `THMB`, its size, version, width and height (big-endian),
//!   bytes per pixel, then (version 2) the pixel format's losses and
//!   shifts; pixels big-endian. Version 1 is RGB565.
//!
//! Other engines' own formats show their file name and time only.

use std::path::Path;

use super::pixels::Rgba;
use super::{Card, Entry, mtime, sorted};

/// What a save file says about itself.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Slot {
    pub description: String,
    /// `YYYY-MM-DD HH:MM`, as ScummVM writes it.
    pub when: Option<String>,
    pub playtime_ms: u32,
    pub thumbnail: Option<Rgba>,
}

/// `<target>.s01` / `<target>.001` -> (target, slot).
pub fn name_slot(file: &str) -> Option<(&str, u32)> {
    let (target, ext) = file.rsplit_once('.')?;
    let digits = ext.strip_prefix('s').unwrap_or(ext);
    let ok =
        !target.is_empty() && (2..=3).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit());
    ok.then(|| Some((target, digits.parse().ok()?))).flatten()
}

fn be16(b: &[u8], i: usize) -> Option<u32> {
    Some(u16::from_be_bytes(b.get(i..i + 2)?.try_into().ok()?) as u32)
}

fn be32(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

fn le32(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

fn when(date: u32, time: u32) -> Option<String> {
    let (y, m, d) = (date & 0xffff, (date >> 16) & 0xff, date >> 24);
    ((1980..2200).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d)).then(|| {
        format!(
            "{y:04}-{m:02}-{d:02} {:02}:{:02}",
            (time >> 8) & 0xff,
            time & 0xff
        )
    })
}

/// The thumbnail at `at`, and where it ends.
pub fn thumbnail(b: &[u8], at: usize) -> Option<(Rgba, usize)> {
    if b.get(at..at + 4)? != b"THMB" && b.get(at..at + 4)? != b"BMHT" {
        return None;
    }
    let size = be32(b, at + 4)? as usize;
    let version = *b.get(at + 8)?;
    let (w, h) = (be16(b, at + 9)?, be16(b, at + 11)?);
    let bpp = *b.get(at + 13)? as usize;
    let (loss, shift, data) = if version >= 2 {
        let f = b.get(at + 14..at + 22)?;
        ([f[0], f[1], f[2], f[3]], [f[4], f[5], f[6], f[7]], at + 22)
    } else {
        ([3, 2, 3, 8], [11, 5, 0, 0], at + 14)
    };
    if !(1..=1024).contains(&w) || !(1..=1024).contains(&h) || !matches!(bpp, 2 | 4) {
        return None;
    }
    let mut img = Rgba::new(w, h);
    for i in 0..(w * h) as usize {
        let p = data + i * bpp;
        let v = if bpp == 2 { be16(b, p)? } else { be32(b, p)? };
        let ch = |k: usize| -> u8 {
            let bits = 8 - loss[k].min(8) as u32;
            if bits == 0 {
                return 255;
            }
            let raw = (v >> shift[k]) & ((1 << bits) - 1);
            ((raw * 255) / ((1 << bits) - 1)) as u8
        };
        img.set(i as u32 % w, i as u32 / w, [ch(0), ch(1), ch(2), ch(3)]);
    }
    Some((img, at + size.max(data - at)))
}

/// A save file's description, time and thumbnail, when it has a header
/// ScummVM's own code writes.
pub fn read(b: &[u8]) -> Option<Slot> {
    if b.starts_with(b"SCVM") {
        let name = b.get(12..44)?;
        let end = name.iter().position(|&c| c == 0).unwrap_or(32);
        let mut slot = Slot {
            description: String::from_utf8_lossy(&name[..end]).trim().to_owned(),
            ..Slot::default()
        };
        let mut at = 44;
        if let Some((t, next)) = thumbnail(b, at) {
            slot.thumbnail = Some(t);
            at = next;
        }
        if b.get(at..at + 4) == Some(b"INFO") && be32(b, at + 4)? >= 2 {
            slot.playtime_ms = be32(b, at + 16)?.saturating_mul(1000);
            slot.when = when(be32(b, at + 20)?, be16(b, at + 24)?);
        }
        return Some(slot);
    }
    let start = le32(b, b.len().checked_sub(4)?)? as usize;
    if start >= b.len() - 4 || b.get(start..start + 6)? != b"SVMCR\0" {
        return None;
    }
    let version = *b.get(start + 6)?;
    let date = le32(b, start + 7)?;
    let time = u16::from_le_bytes(b.get(start + 11..start + 13)?.try_into().ok()?) as u32;
    let playtime_ms = le32(b, start + 13)?;
    let mut at = start + 17;
    let mut description = String::new();
    if version > 1 {
        let len = *b.get(at)? as usize;
        description = String::from_utf8_lossy(b.get(at + 1..at + 1 + len)?).into_owned();
        at += 1 + len;
    }
    if version >= 4 {
        at += 1;
    }
    Some(Slot {
        description,
        when: when(date, time),
        playtime_ms,
        thumbnail: thumbnail(b, at).map(|(t, _)| t),
    })
}

/// The saves in `dir`, a card a target; `title` names a target's game.
pub fn cards(dir: &Path, title: impl Fn(&str) -> Option<String>) -> Vec<Card> {
    let mut by_target: std::collections::BTreeMap<String, Vec<Entry>> = Default::default();
    for e in sorted(dir) {
        let p = e.path();
        let file = e.file_name().to_string_lossy().into_owned();
        let Some((target, slot)) = name_slot(&file) else {
            continue;
        };
        if !p.is_file() {
            continue;
        }
        let bytes = std::fs::read(&p).unwrap_or_default();
        let s = read(&bytes).unwrap_or_default();
        let play = s.playtime_ms / 60_000;
        by_target.entry(target.to_owned()).or_default().push(Entry {
            id: file.clone(),
            title: if s.description.is_empty() {
                format!("Slot {slot}")
            } else {
                s.description
            },
            subtitle: s.when.unwrap_or_default(),
            detail: if play > 0 {
                format!("Slot {slot} · played {}:{:02}", play / 60, play % 60)
            } else {
                format!("Slot {slot}")
            },
            slot: slot.min(u16::MAX as u32) as u16,
            size: bytes.len() as u64,
            modified: mtime(&p),
            banner: s.thumbnail.and_then(|t| t.data_url()),
            path: p,
            ..Entry::default()
        });
    }
    by_target
        .into_iter()
        .map(|(target, mut entries)| {
            entries.sort_by_key(|e| e.slot);
            for e in &mut entries {
                e.game = title(&target);
            }
            Card {
                name: title(&target).unwrap_or_else(|| target.clone()),
                path: dir.to_path_buf(),
                editable: true,
                note: None,
                entries,
                ..Card::default()
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thumb() -> Vec<u8> {
        // 1 x 1, version 1 (RGB565): pure green.
        let mut t = b"THMB".to_vec();
        t.extend(16u32.to_be_bytes());
        t.push(1);
        t.extend(1u16.to_be_bytes());
        t.extend(1u16.to_be_bytes());
        t.push(2);
        t.extend(0x07e0u16.to_be_bytes());
        t
    }

    #[test]
    fn names_give_target_and_slot() {
        assert_eq!(name_slot("monkey.s01"), Some(("monkey", 1)));
        assert_eq!(name_slot("sky.012"), Some(("sky", 12)));
        assert_eq!(name_slot("scummvm.ini"), None);
        assert_eq!(name_slot("monkey.s1x"), None);
    }

    #[test]
    fn the_extended_header_at_the_end() {
        let mut b = b"game state".to_vec();
        let start = b.len() as u32;
        b.extend(b"SVMCR\0");
        b.push(4);
        b.extend(((17u32 << 24) | (12 << 16) | 2026).to_le_bytes());
        b.extend(((21u16) << 8 | 5).to_le_bytes());
        b.extend(3_600_000u32.to_le_bytes());
        b.push(9);
        b.extend(b"Graveyard");
        b.push(0);
        b.extend(thumb());
        b.extend(start.to_le_bytes());
        let s = read(&b).unwrap();
        assert_eq!(s.description, "Graveyard");
        assert_eq!(s.when.as_deref(), Some("2026-12-17 21:05"));
        assert_eq!(s.playtime_ms, 3_600_000);
        assert_eq!(s.thumbnail.unwrap().pixels, [0, 255, 0, 255]);
    }

    #[test]
    fn scumm_s_own_header() {
        let mut b = b"SCVM".to_vec();
        b.extend(0u32.to_le_bytes());
        b.extend(100u32.to_le_bytes());
        let mut name = [0u8; 32];
        name[..9].copy_from_slice(b"Melee Isl");
        b.extend(name);
        b.extend(thumb());
        b.extend(b"INFO");
        b.extend(2u32.to_be_bytes());
        b.extend(26u32.to_be_bytes());
        b.extend(0u32.to_be_bytes());
        b.extend(90u32.to_be_bytes());
        b.extend(((1u32 << 24) | (2 << 16) | 2025).to_be_bytes());
        b.extend((9u16 << 8 | 30).to_be_bytes());
        let s = read(&b).unwrap();
        assert_eq!(s.description, "Melee Isl");
        assert_eq!(s.when.as_deref(), Some("2025-02-01 09:30"));
        assert_eq!(s.playtime_ms, 90_000);
        assert!(s.thumbnail.is_some());
    }

    #[test]
    fn a_card_a_game() {
        let t = tempfile::tempdir().unwrap();
        for f in ["monkey.s02", "monkey.s01", "sky.001", "notes.txt"] {
            std::fs::write(t.path().join(f), b"x").unwrap();
        }
        let c = cards(t.path(), |t| {
            (t == "monkey").then(|| "The Secret of Monkey Island".into())
        });
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].name, "The Secret of Monkey Island");
        assert_eq!(c[0].entries.iter().map(|e| e.slot).collect::<Vec<_>>(), [1, 2]);
        assert_eq!(c[1].name, "sky");
        assert_eq!(c[1].entries[0].title, "Slot 1");
    }
}
