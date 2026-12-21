//! The one table of copier headers and byte orders. Nothing else in romforge
//! detects them.
//!
//! Every file is hashed twice: raw, and normalized (header stripped, bytes
//! put back in the DAT's order) when one of these rules fires. Matching
//! accepts either, so a false positive (e.g. the size-only SNES rule) costs
//! nothing but an extra hash. Files are never rewritten for this.

/// A trimmed card's full size, from its first bytes.
type FullSize = fn(prefix: &[u8]) -> Option<u64>;

#[derive(Debug, Clone, Copy)]
pub struct HeaderRule {
    /// Stable id stored in the database.
    pub kind: &'static str,
    /// Bytes to skip.
    pub len: usize,
    /// How the bytes after the header are put back in order.
    pub reorder: Reorder,
    /// The systems (keys in `systems/table.rs`) whose dumps carry it.
    pub systems: &'static [&'static str],
    /// Told by a magic number, so the header alone says the system; a
    /// rule told by size only (`snes-copier`) just narrows the extension's.
    pub magic: bool,
    detect: fn(prefix: &[u8], size: u64) -> bool,
    /// For a trimmed dump: the full size its own header gives. The DAT's
    /// form is the file filled up to it with `0xFF`, as the card was.
    full: Option<FullSize>,
}

impl HeaderRule {
    /// The `0xFF` bytes that follow a file of `size` in the DAT's form
    /// (none but for a trimmed dump).
    pub fn fill(&self, prefix: &[u8], size: u64) -> u64 {
        self.full
            .and_then(|f| f(prefix))
            .map_or(0, |full| full.saturating_sub(size))
    }
}

/// The byte trimmed cards are filled with.
pub const FILL: u8 = 0xFF;

/// Byte orders that dumps come in besides the DAT's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reorder {
    None,
    /// Each 16-bit word swapped (N64 `.v64`).
    Swap16,
    /// Each 32-bit word reversed (N64 `.n64`).
    Swap32,
    /// Super Magic Drive interleave: in each 16 KiB block the first half
    /// holds the odd bytes, the second half the even ones (Mega Drive `.smd`).
    SmdBlocks,
}

impl Reorder {
    /// Bytes reordered as one piece.
    pub fn unit(self) -> usize {
        match self {
            Reorder::None => 1,
            Reorder::Swap16 => 2,
            Reorder::Swap32 => 4,
            Reorder::SmdBlocks => SMD_BLOCK,
        }
    }

    /// Reorder whole units of `data` (a multiple of [`unit`](Self::unit))
    /// into `out`.
    pub fn apply(self, data: &[u8], out: &mut Vec<u8>) {
        out.clear();
        match self {
            Reorder::None => out.extend_from_slice(data),
            Reorder::Swap16 => {
                for w in data.as_chunks::<2>().0 {
                    out.extend_from_slice(&[w[1], w[0]]);
                }
            }
            Reorder::Swap32 => {
                for w in data.as_chunks::<4>().0 {
                    out.extend_from_slice(&[w[3], w[2], w[1], w[0]]);
                }
            }
            Reorder::SmdBlocks => {
                for block in data.as_chunks::<SMD_BLOCK>().0 {
                    let (odd, even) = block.split_at(SMD_BLOCK / 2);
                    for (e, o) in even.iter().zip(odd) {
                        out.extend_from_slice(&[*e, *o]);
                    }
                }
            }
        }
    }
}

const SMD_BLOCK: usize = 16 * 1024;

/// The first word of an N64 ROM in each byte order (`.z64` is the DAT's).
const N64_V64: [u8; 4] = [0x37, 0x80, 0x40, 0x12];
const N64_N64: [u8; 4] = [0x40, 0x12, 0x37, 0x80];

/// Bytes of a file's start that must be read before calling [`detect`].
pub const HEADER_PREFIX_LEN: usize = 0x200;

pub const HEADERS: &[HeaderRule] = &[
    // iNES and NES 2.0 share the magic and the 16-byte length.
    HeaderRule {
        kind: "ines",
        len: 16,
        reorder: Reorder::None,
        systems: &["NES"],
        magic: true,
        detect: |p, _| p.starts_with(b"NES\x1a"),
        full: None,
    },
    HeaderRule {
        kind: "fds",
        len: 16,
        reorder: Reorder::None,
        systems: &["FDS"],
        magic: true,
        detect: |p, _| p.starts_with(b"FDS\x1a"),
        full: None,
    },
    HeaderRule {
        kind: "lynx",
        len: 64,
        reorder: Reorder::None,
        systems: &["Lynx"],
        magic: true,
        detect: |p, _| p.starts_with(b"LYNX"),
        full: None,
    },
    HeaderRule {
        kind: "a7800",
        len: 128,
        reorder: Reorder::None,
        systems: &["Atari 7800"],
        magic: true,
        detect: |p, _| p.get(1..10) == Some(b"ATARI7800"),
        full: None,
    },
    HeaderRule {
        kind: "n64-v64",
        len: 0,
        reorder: Reorder::Swap16,
        systems: &["N64"],
        magic: true,
        detect: |p, size| p.starts_with(&N64_V64) && size % 4 == 0,
        full: None,
    },
    HeaderRule {
        kind: "n64-n64",
        len: 0,
        reorder: Reorder::Swap32,
        systems: &["N64"],
        magic: true,
        detect: |p, size| p.starts_with(&N64_N64) && size % 4 == 0,
        full: None,
    },
    // Super Magic Drive: a 512-byte header (bytes 8-9 are AA BB, byte 1 is
    // 3), then interleaved 16 KiB blocks. Before the SNES rule, which the
    // size would also fire.
    HeaderRule {
        kind: "smd",
        len: 512,
        reorder: Reorder::SmdBlocks,
        systems: &["Genesis"],
        magic: true,
        detect: |p, size| {
            p.get(1) == Some(&3) && p.get(8..10) == Some(&[0xAA, 0xBB]) && size % SMD_BLOCK as u64 == 512
        },
        full: None,
    },
    // Trimmed Nintendo DS and 3DS cards: the unused end (all 0xFF) cut
    // off. No-Intro lists whole cards, so the rest is filled back in.
    // Before the SNES rule, which a trimmed size may also fire.
    HeaderRule {
        kind: "nds-trim",
        len: 0,
        reorder: Reorder::None,
        systems: &["Nintendo DS"],
        magic: true,
        detect: |p, size| trimmed(nds_card(p), size),
        full: Some(|p| nds_card(p).map(|(_, full)| full)),
    },
    HeaderRule {
        kind: "3ds-trim",
        len: 0,
        reorder: Reorder::None,
        systems: &["Nintendo 3DS"],
        magic: true,
        detect: |p, size| trimmed(ncsd_card(p), size),
        full: Some(|p| ncsd_card(p).map(|(_, full)| full)),
    },
    // SMC/SWC/FIG copier header: ROM data is always a multiple of 1 KiB.
    // Also strips PC Engine copier headers (their data is a multiple of
    // 128 KiB), so those need no rule of their own.
    HeaderRule {
        kind: "snes-copier",
        len: 512,
        reorder: Reorder::None,
        systems: &["SNES", "TurboGrafx-16", "SuperGrafx"],
        magic: false,
        detect: |_, size| size % 1024 == 512,
        full: None,
    },
];

/// Whether a file of `size` is a card of `(used, full)` bytes cut short:
/// all its data there, its end gone.
fn trimmed(card: Option<(u64, u64)>, size: u64) -> bool {
    card.is_some_and(|(used, full)| used <= size && size < full)
}

/// A Nintendo DS header (GBATEK): the logo's CRC16 at 0x15C is always
/// CF56 and the header's own CRC16 at 0x15E covers 0..0x15E. The data
/// used ends at 0x80; the chip holds 128 KiB << byte 0x14.
fn nds_card(p: &[u8]) -> Option<(u64, u64)> {
    let h = p.get(..0x160)?;
    let le16 = |at: usize| u16::from_le_bytes([h[at], h[at + 1]]);
    if le16(0x15C) != 0xCF56 || le16(0x15E) != crc16(&h[..0x15E]) || h[0x14] > 0x0F {
        return None;
    }
    let used = u32::from_le_bytes(h[0x80..0x84].try_into().ok()?) as u64;
    let full = (128u64 << 10) << h[0x14];
    (used > 0x200 && used <= full).then_some((used, full))
}

/// A 3DS card image (NCSD, 3dbrew): "NCSD" at 0x100, the image's size
/// at 0x104 and eight partitions (offset, size) from 0x120, all in media
/// units of 0x200 << byte 0x18E.
fn ncsd_card(p: &[u8]) -> Option<(u64, u64)> {
    let h = p.get(..0x190)?;
    if &h[0x100..0x104] != b"NCSD" || h[0x18E] > 7 {
        return None;
    }
    let unit = 0x200u64 << h[0x18E];
    let le32 = |at: usize| u32::from_le_bytes([h[at], h[at + 1], h[at + 2], h[at + 3]]) as u64;
    let full = le32(0x104) * unit;
    let used = (0..8)
        .map(|i| (le32(0x120 + 8 * i) + le32(0x124 + 8 * i)) * unit)
        .max()?;
    (used > 0x200 && used <= full).then_some((used, full))
}

/// CRC-16/MODBUS, the DS header's checksum.
fn crc16(data: &[u8]) -> u16 {
    data.iter().fold(0xFFFF, |mut crc, &b| {
        crc ^= b as u16;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xA001
            } else {
                crc >> 1
            };
        }
        crc
    })
}

/// Find the header rule for a file, given its first bytes (at least
/// [`HEADER_PREFIX_LEN`] when the file is that long) and its total size.
pub fn detect(prefix: &[u8], size: u64) -> Option<&'static HeaderRule> {
    HEADERS
        .iter()
        .find(|h| size > h.len as u64 && (h.detect)(prefix, size))
}

/// The rule stored as `kind` (a file's `header_kind`).
pub fn by_kind(kind: &str) -> Option<&'static HeaderRule> {
    HEADERS.iter().find(|h| h.kind == kind)
}

#[cfg(test)]
pub(crate) mod tests;
