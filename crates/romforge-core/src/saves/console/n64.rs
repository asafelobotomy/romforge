//! N64 Controller Paks: 32 KiB, 128 pages of 256 bytes. Pages 3 and 4
//! hold the note table (16 notes: game code, publisher, first page, the
//! note's name and extension in the N64's own characters); page 1 the
//! page links each note's size follows. Read as `.mpk` files and inside
//! Mupen64Plus-Next's and ParaLLEl's `.srm` (EEPROM, then four paks, then
//! SRAM and Flash). The console's own manager was a text list, so this is
//! one too. Read-only.

use std::path::Path;

use super::{Card, Entry, mtime, sorted};

pub const PAK: usize = 0x8000;
/// Mupen64Plus' packed save: 2 KiB EEPROM, four paks, 32 KiB SRAM, 128 KiB
/// Flash.
pub const MUPEN_SRM: usize = 0x800 + 4 * PAK + 0x8000 + 0x20000;
const PAGE: usize = 256;

/// A note on a pak.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    /// Game code and publisher (`NSME01`).
    pub code: String,
    pub name: String,
    pub pages: u16,
}

/// The N64's characters (from 0x0f: space, digits, A to Z, then signs); the
/// katakana after them show as `·`.
fn char_of(c: u8) -> Option<char> {
    Some(match c {
        0 => return None,
        0x0f => ' ',
        0x10..=0x19 => (b'0' + c - 0x10) as char,
        0x1a..=0x33 => (b'A' + c - 0x1a) as char,
        0x34..=0x41 => b"!\"#'*+,-./:=?@"[(c - 0x34) as usize] as char,
        _ => '·',
    })
}

fn n64_text(b: &[u8]) -> String {
    b.iter()
        .map_while(|&c| char_of(c))
        .collect::<String>()
        .trim()
        .to_owned()
}

/// The notes on a pak's 32 KiB, if it is formatted (an empty or
/// unformatted pak has none).
pub fn notes(pak: &[u8]) -> Vec<Note> {
    if pak.len() < PAK {
        return Vec::new();
    }
    let links = &pak[PAGE..2 * PAGE];
    let next = |p: usize| u16::from_be_bytes([links[p * 2], links[p * 2 + 1]]) as usize;
    let mut out = Vec::new();
    for n in pak[3 * PAGE..5 * PAGE].chunks(32) {
        let start = u16::from_be_bytes([n[6], n[7]]) as usize;
        if n[..4] == [0; 4] || !(5..128).contains(&start) {
            continue;
        }
        let mut pages = 1;
        let mut at = start;
        while pages < 128 {
            match next(at) {
                p if (5..128).contains(&p) => {
                    at = p;
                    pages += 1;
                }
                _ => break,
            }
        }
        let ext = n64_text(&n[0x0c..0x0d]);
        let name = n64_text(&n[0x10..0x20]);
        out.push(Note {
            code: n[..6]
                .iter()
                .map(|&c| if c.is_ascii_alphanumeric() { c as char } else { '_' })
                .collect(),
            name: if ext.is_empty() {
                name
            } else {
                format!("{name}.{ext}")
            },
            pages,
        });
    }
    out
}

/// The paks in `dir` (`Saves/N64/`): each `.mpk`, and each of the four in
/// a Mupen64Plus `.srm` that holds a note.
pub fn cards(dir: &Path) -> Vec<Card> {
    let mut out = Vec::new();
    for e in sorted(dir) {
        let p = e.path();
        let Ok(meta) = e.metadata() else { continue };
        let len = meta.len() as usize;
        if !meta.is_file() || (len != PAK && len != MUPEN_SRM) {
            continue;
        }
        let Ok(b) = std::fs::read(&p) else { continue };
        let file = e.file_name().to_string_lossy().into_owned();
        let paks: Vec<(String, &[u8])> = if len == PAK {
            vec![(file.clone(), &b[..])]
        } else {
            (0..4)
                .map(|i| {
                    (
                        format!("{file} (Controller Pak {})", i + 1),
                        &b[0x800 + i * PAK..0x800 + (i + 1) * PAK],
                    )
                })
                .collect()
        };
        for (name, pak) in paks {
            let notes = notes(pak);
            if notes.is_empty() && len != PAK {
                continue;
            }
            let used: u16 = notes.iter().map(|n| n.pages).sum();
            let entries = notes
                .into_iter()
                .enumerate()
                .map(|(i, n)| Entry {
                    id: i.to_string(),
                    title: n.name,
                    subtitle: n.code.clone(),
                    serial: Some(n.code[..4].to_owned()),
                    blocks: n.pages,
                    size: n.pages as u64 * PAGE as u64,
                    modified: mtime(&p),
                    path: p.clone(),
                    ..Entry::default()
                })
                .collect();
            out.push(Card {
                name,
                path: p.clone(),
                editable: false,
                note: None,
                blocks: 123,
                free: 123u16.saturating_sub(used),
                entries,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pak_lists_its_notes_in_its_own_characters() {
        let mut pak = vec![0u8; PAK];
        // Note 0: game NSME01, pages 5 then 6.
        let links = PAGE;
        pak[links + 5 * 2..links + 5 * 2 + 2].copy_from_slice(&6u16.to_be_bytes());
        pak[links + 6 * 2..links + 6 * 2 + 2].copy_from_slice(&1u16.to_be_bytes());
        let n = 3 * PAGE;
        pak[n..n + 6].copy_from_slice(b"NSME01");
        pak[n + 6..n + 8].copy_from_slice(&5u16.to_be_bytes());
        // "MARIO 64"
        pak[n + 0x10..n + 0x18].copy_from_slice(&[0x26, 0x1a, 0x2b, 0x22, 0x28, 0x0f, 0x16, 0x14]);
        let notes = notes(&pak);
        assert_eq!(
            notes,
            vec![Note {
                code: "NSME01".into(),
                name: "MARIO 64".into(),
                pages: 2
            }]
        );
        assert!(super::notes(&vec![0u8; PAK]).is_empty());
    }
}
