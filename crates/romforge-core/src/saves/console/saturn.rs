//! Saturn backup memory: the internal 32 KiB (Beetle's `.bkr`) and the
//! cartridge (`.bcr`), as the console's own memory manager listed it: each
//! save's name, comment, language and date, and its size. Blocks of 64
//! bytes (512 on the cartridge); a save's first block starts with
//! 0x80000000. A file holding every byte twice (the RAM sits on odd
//! addresses: Yabause's and Kronos' layout) is read from its odd bytes.
//! Read-only.

use std::path::Path;

use super::{Card, Entry, mtime, sorted, text};

const MAGIC: &[u8] = b"BackUpRam Format";

/// A save in backup memory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Save {
    pub name: String,
    pub comment: String,
    pub language: &'static str,
    /// Seconds since 1970.
    pub date: u64,
    pub size: u32,
}

/// The memory as bytes: a file holding each byte at odd addresses read
/// from those.
fn plain(b: &[u8]) -> Option<Vec<u8>> {
    if b.starts_with(MAGIC) {
        return Some(b.to_vec());
    }
    let odd: Vec<u8> = b.iter().skip(1).step_by(2).copied().collect();
    odd.starts_with(MAGIC).then_some(odd)
}

/// The saves in backup memory, if these bytes are one.
pub fn saves(file: &[u8]) -> Option<Vec<Save>> {
    let b = plain(file)?;
    let block = if b.len() > 0x8000 { 512 } else { 64 };
    let mut out = Vec::new();
    for at in (2 * block..b.len()).step_by(block) {
        let s = &b[at..(at + block).min(b.len())];
        if s.len() < 0x22 || s[..4] != [0x80, 0, 0, 0] {
            continue;
        }
        let minutes = u32::from_be_bytes([s[0x1a], s[0x1b], s[0x1c], s[0x1d]]) as u64;
        out.push(Save {
            name: text::latin(&s[4..15]),
            language: ["Japanese", "English", "French", "German", "Spanish", "Italian"]
                .get(s[15] as usize)
                .copied()
                .unwrap_or(""),
            comment: text::shift_jis(&s[0x10..0x1a]),
            // Minutes since 1980-01-01.
            date: 315_532_800 + minutes * 60,
            size: u32::from_be_bytes([s[0x1e], s[0x1f], s[0x20], s[0x21]]),
        });
    }
    Some(out)
}

/// The backup memories in `dir` (`Saves/Saturn/`).
pub fn cards(dir: &Path) -> Vec<Card> {
    let mut out = Vec::new();
    for e in sorted(dir) {
        let p = e.path();
        if e.metadata().is_ok_and(|m| !m.is_file() || m.len() > 8 << 20) || e.metadata().is_err() {
            continue;
        }
        let Some(saves) = std::fs::read(&p).ok().as_deref().and_then(saves) else {
            continue;
        };
        let entries = saves
            .into_iter()
            .enumerate()
            .map(|(i, s)| Entry {
                id: i.to_string(),
                title: s.name.clone(),
                subtitle: s.comment,
                detail: s.language.to_owned(),
                size: s.size as u64,
                modified: if s.date > 315_532_800 { s.date } else { mtime(&p) },
                path: p.clone(),
                ..Entry::default()
            })
            .collect();
        out.push(Card {
            name: e.file_name().to_string_lossy().into_owned(),
            path: p.clone(),
            editable: false,
            entries,
            ..Card::default()
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory() -> Vec<u8> {
        let mut b = vec![0u8; 0x8000];
        for i in 0..4 {
            b[i * 16..i * 16 + 16].copy_from_slice(MAGIC);
        }
        let s = 2 * 64;
        b[s] = 0x80;
        b[s + 4..s + 15].copy_from_slice(b"NIGHTS_0001");
        b[s + 15] = 1;
        b[s + 0x10..s + 0x15].copy_from_slice(b"Dream");
        b[s + 0x1a..s + 0x1e].copy_from_slice(&1u32.to_be_bytes());
        b[s + 0x1e..s + 0x22].copy_from_slice(&1000u32.to_be_bytes());
        b
    }

    #[test]
    fn backup_memory_lists_its_saves_either_layout() {
        let plain = memory();
        let doubled: Vec<u8> = plain.iter().flat_map(|&c| [0xff, c]).collect();
        for b in [plain, doubled] {
            let s = saves(&b).unwrap();
            assert_eq!(s.len(), 1);
            assert_eq!(
                (s[0].name.as_str(), s[0].comment.as_str(), s[0].language),
                ("NIGHTS_0001", "Dream", "English")
            );
            assert_eq!((s[0].date, s[0].size), (315_532_860, 1000));
        }
        assert!(saves(&[0u8; 64]).is_none());
    }
}
