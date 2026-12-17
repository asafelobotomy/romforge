//! PlayStation memory cards: 128 KiB, 16 blocks of 8 KiB. Block 0 is the
//! directory (a frame of 128 bytes for each of the 15 save blocks); each
//! save takes one or more blocks, linked through the directory. A save's
//! first block opens with its title (Shift-JIS) and its 16 × 16 icon of 1
//! to 3 frames. Read here as raw cards (`.mcd`, `.mcr`, `.srm`: DuckStation,
//! the Beetle and PCSX cores), and read-only behind DexDrive's (`.gme`) and
//! Connectix VGS's (`.vgs`, `.mem`) headers.
//!
//! The formats are those the BIOS writes; our own parser (the directory
//! is a few fixed frames), not `psxmem` (PLAN.md, stage 3). Changes are in
//! [`edit`].

use super::pixels::{self, Rgba};
use super::text;

pub mod edit;

/// A card's size, without any header.
pub const CARD: usize = 128 * 1024;
/// A block's size; a save takes whole blocks.
pub const BLOCK: usize = 8 * 1024;
pub(super) const FRAME: usize = 128;
/// Save blocks on a card.
pub const SLOTS: usize = 15;

/// A directory frame's state: a save's first, middle and last block.
pub(super) const FIRST: u32 = 0x51;
pub(super) const MIDDLE: u32 = 0x52;
pub(super) const LAST: u32 = 0x53;
/// Free (0xa1 to 0xa3: a deleted save's blocks, free to write over).
pub(super) const FREE: u32 = 0xa0;
/// No next block.
pub(super) const END: u16 = 0xffff;

/// A card read from its file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    /// The bytes of the header before the card (0 for a raw card).
    pub prefix: usize,
    /// The card itself, [`CARD`] bytes.
    pub body: Vec<u8>,
}

/// One save on a card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Save {
    /// Its blocks (0 to 14), first block first.
    pub blocks: Vec<usize>,
    /// The name in the directory (`BASLUS-00892FF7SAVE00`).
    pub name: String,
    pub title: String,
    pub icon: Vec<Rgba>,
}

impl Save {
    pub fn first(&self) -> usize {
        self.blocks[0]
    }
}

/// Where a card starts in a file of these bytes, if it is one.
fn body_offset(b: &[u8]) -> Option<usize> {
    let at = if b.len() == CARD {
        0
    } else if b.len() == 3904 + CARD && b.starts_with(b"123-456-STD") {
        3904
    } else if b.len() == 64 + CARD && b.starts_with(b"VgsM") {
        64
    } else {
        return None;
    };
    b[at..].starts_with(b"MC").then_some(at)
}

fn le32(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

fn le16(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

impl Card {
    /// The card in a file's bytes, if they hold one.
    pub fn read(bytes: &[u8]) -> Option<Card> {
        let at = body_offset(bytes)?;
        Some(Card {
            prefix: at,
            body: bytes[at..at + CARD].to_vec(),
        })
    }

    /// A card with nothing on it, as the BIOS formats one.
    pub fn blank() -> Card {
        let mut body = vec![0u8; CARD];
        body[0] = b'M';
        body[1] = b'C';
        fix_checksum(&mut body[..FRAME]);
        for slot in 0..SLOTS {
            let f = frame_mut(&mut body, slot);
            f[..4].copy_from_slice(&FREE.to_le_bytes());
            f[8..10].copy_from_slice(&END.to_le_bytes());
            fix_checksum(f);
        }
        // The broken-sector list (frames 16 to 35): none.
        for i in 16..36 {
            let f = &mut body[i * FRAME..(i + 1) * FRAME];
            f[..4].copy_from_slice(&0xffff_ffffu32.to_le_bytes());
            f[8..10].copy_from_slice(&END.to_le_bytes());
            fix_checksum(f);
        }
        Card { prefix: 0, body }
    }

    /// The directory frame of save block `slot`.
    pub(super) fn frame(&self, slot: usize) -> &[u8] {
        &self.body[(slot + 1) * FRAME..(slot + 2) * FRAME]
    }

    pub(super) fn state(&self, slot: usize) -> u32 {
        le32(self.frame(slot), 0)
    }

    /// Save block `slot` itself.
    pub(super) fn block(&self, slot: usize) -> &[u8] {
        &self.body[(slot + 1) * BLOCK..(slot + 2) * BLOCK]
    }

    /// The blocks free to write (free, or holding a deleted save).
    pub fn free(&self) -> Vec<usize> {
        (0..SLOTS)
            .filter(|&s| matches!(self.state(s), 0xa0..=0xa3))
            .collect()
    }

    /// The saves on the card, by their first block. A save whose chain of
    /// blocks is broken is left out.
    pub fn saves(&self) -> Vec<Save> {
        (0..SLOTS)
            .filter(|&s| self.state(s) == FIRST)
            .filter_map(|s| self.save_at(s))
            .collect()
    }

    /// The save whose first block is `slot`.
    pub fn save_at(&self, slot: usize) -> Option<Save> {
        if self.state(slot) != FIRST {
            return None;
        }
        let blocks = self.chain(slot)?;
        let f = self.frame(slot);
        let name = text::latin(&f[0x0a..0x0a + 21]);
        let (title, icon) = title_and_icon(self.block(slot));
        Some(Save {
            blocks,
            name,
            title,
            icon,
        })
    }

    /// The blocks of the save starting at `slot`, if each link is right.
    fn chain(&self, slot: usize) -> Option<Vec<usize>> {
        let mut out = vec![slot];
        let mut at = slot;
        loop {
            let next = le16(self.frame(at), 8);
            if next == END {
                let last = self.state(at);
                return (last == FIRST && out.len() == 1 || last == LAST).then_some(out);
            }
            let next = next as usize;
            if next >= SLOTS || out.contains(&next) {
                return None;
            }
            if !matches!(self.state(next), MIDDLE | LAST) {
                return None;
            }
            out.push(next);
            at = next;
        }
    }

    /// The file's bytes with this card: `original`'s header kept.
    pub fn to_file(&self, original: &[u8]) -> Vec<u8> {
        let mut out = original.get(..self.prefix).unwrap_or_default().to_vec();
        out.extend_from_slice(&self.body);
        out
    }
}

/// The title and the icon's frames of a save's first block.
fn title_and_icon(block: &[u8]) -> (String, Vec<Rgba>) {
    if !block.starts_with(b"SC") {
        return (String::new(), Vec::new());
    }
    let title = text::shift_jis(&block[4..4 + 64]);
    let mut palette = [[0u8; 4]; 16];
    for (i, c) in palette.iter_mut().enumerate() {
        *c = pixels::bgr555(le16(block, 0x60 + i * 2));
    }
    let frames = match block[2] {
        0x11 => 1,
        0x12 => 2,
        0x13 => 3,
        _ => 0,
    };
    let icon = (0..frames)
        .filter_map(|i| pixels::ps1_icon(&block[FRAME * (i + 1)..], &palette))
        .collect();
    (title, icon)
}

pub(super) fn frame_mut(body: &mut [u8], slot: usize) -> &mut [u8] {
    &mut body[(slot + 1) * FRAME..(slot + 2) * FRAME]
}

/// A directory frame's last byte: the XOR of the 127 before it.
pub(super) fn fix_checksum(frame: &mut [u8]) {
    frame[FRAME - 1] = frame[..FRAME - 1].iter().fold(0, |a, b| a ^ b);
}

#[cfg(test)]
pub(crate) mod tests;
