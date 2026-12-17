//! A raw GameCube card (Dolphin's `MemoryCardA.<region>.raw`): block 0 its
//! header (the card's size in megabits at 0x22), blocks 1 and 2 two copies
//! of the directory (127 entries, the newer one counts), blocks 3 and 4
//! two copies of the block map (each block's next, the newer one counts),
//! the saves from block 5. Read only: a save is copied out of it into a
//! GCI folder, never written into it.

use std::path::Path;

use super::{BLOCK, ENTRY, Gci, entry};
use crate::saves::console::Card;

/// A raw card's directory entries in use and its saves' data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Raw {
    /// Each save: its entry's index in the directory, the entry, its data.
    pub saves: Vec<(usize, Vec<u8>, Vec<u8>)>,
    /// Blocks for saves (the card's, less the 5 the system keeps).
    pub blocks: u16,
    pub free: u16,
}

fn be16(b: &[u8], i: usize) -> u16 {
    u16::from_be_bytes([b[i], b[i + 1]])
}

/// The newer of two copies, by their update counters (which wrap).
fn newer<'a>(a: &'a [u8], b: &'a [u8], counter: usize) -> &'a [u8] {
    let (ca, cb) = (be16(a, counter) as i16, be16(b, counter) as i16);
    if cb.wrapping_sub(ca) > 0 { b } else { a }
}

impl Raw {
    /// A raw card's bytes, if they are one.
    pub fn read(b: &[u8]) -> Option<Raw> {
        if b.len() < 5 * BLOCK || !b.len().is_multiple_of(BLOCK) {
            return None;
        }
        let total = be16(b, 0x22) as usize * 16;
        if total < 5 || total * BLOCK != b.len() {
            return None;
        }
        let block = |n: usize| &b[n * BLOCK..(n + 1) * BLOCK];
        let dir = newer(block(1), block(2), 0x1ffa);
        let bat = newer(block(3), block(4), 0x04);
        let next = |n: usize| -> Option<usize> {
            let at = 0x0a + (n.checked_sub(5)?) * 2;
            (at + 2 <= BLOCK).then(|| be16(bat, at) as usize)
        };
        let mut saves = Vec::new();
        for i in 0..127 {
            let e = &dir[i * ENTRY..(i + 1) * ENTRY];
            if e[..4] == [0xff; 4] {
                continue;
            }
            let count = be16(e, 0x38) as usize;
            let mut at = be16(e, 0x36) as usize;
            let mut data = Vec::with_capacity(count * BLOCK);
            for _ in 0..count {
                if at < 5 || at >= total {
                    break;
                }
                data.extend_from_slice(block(at));
                at = next(at).unwrap_or(0xffff);
            }
            if data.len() == count * BLOCK && count > 0 {
                saves.push((i, e.to_vec(), data));
            }
        }
        let blocks = (total - 5) as u16;
        Some(Raw {
            free: be16(bat, 0x06).min(blocks),
            blocks,
            saves,
        })
    }

    /// The save at directory index `i`, as a GCI.
    pub fn gci(&self, i: usize) -> Option<Gci<'_>> {
        self.saves
            .iter()
            .find(|(n, _, _)| *n == i)
            .map(|(_, e, d)| Gci { entry: e, data: d })
    }

    /// The card as the page shows it.
    pub fn card(&self, path: &Path, name: &str) -> Card {
        let entries = self
            .saves
            .iter()
            .map(|(i, e, d)| entry(i.to_string(), &Gci { entry: e, data: d }, path, d.len() as u64))
            .collect();
        Card {
            name: name.to_owned(),
            path: path.to_path_buf(),
            editable: false,
            note: Some(
                "A raw card: shown and copied from, not changed. Its saves can be copied to a GCI folder."
                    .into(),
            ),
            blocks: self.blocks,
            free: self.free,
            entries,
        }
    }
}
