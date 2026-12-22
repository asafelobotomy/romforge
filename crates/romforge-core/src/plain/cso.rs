//! CSO (PSP and PS2 ISOs, v1 deflate and maxcso's v2 deflate-or-LZ4) and
//! ZSO (LZ4), after maxcso's README_CSO.md and README_ZSO.md: a 0x18-byte
//! header (magic, header size, image size, block size, version, index
//! shift), then one u32 per block and one more for the end. An entry's
//! low 31 bits, shifted, are where the block starts; the next entry's,
//! where it ends; the top bit marks a block stored plain (in v2: LZ4,
//! a block as big as a plain one being stored plain).

use std::io::{self, Read, Seek, SeekFrom};

use super::bad;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Cso1,
    Cso2,
    Zso,
}

/// The largest block read (maxcso allows up to 128 KiB; PS2 tools 2 KiB).
const MAX_BLOCK: u64 = 1 << 20;

pub struct Cso<R> {
    file: R,
    /// Where the file is (so a block right after the last isn't seeked to).
    pos: u64,
    kind: Kind,
    index: Vec<u32>,
    shift: u32,
    block: u64,
    total: u64,
    next: usize,
    out: Vec<u8>,
    at: usize,
}

/// A CSO or ZSO's image size and the image; `None` for a Wii / GameCube
/// CISO, which shares the magic but isn't a CSO.
pub fn open<R: Read + Seek>(mut file: R) -> io::Result<Option<(u64, Cso<R>)>> {
    let mut h = [0u8; 0x18];
    file.read_exact(&mut h)?;
    let le32 = |at: usize| u32::from_le_bytes([h[at], h[at + 1], h[at + 2], h[at + 3]]);
    // Dolphin's CISO: a block size (2 MiB or so) where a CSO has 0x18 (or 0).
    if le32(4) > 0x18 {
        return Ok(None);
    }
    let total = u64::from_le_bytes(h[8..16].try_into().unwrap_or_default());
    let block = le32(16) as u64;
    let (version, shift) = (h[20], h[21] as u32);
    let kind = match (&h[..4], version) {
        (b"ZISO", _) => Kind::Zso,
        (_, 2) => Kind::Cso2,
        (_, 0 | 1) => Kind::Cso1,
        _ => return Err(bad("CSO: an unknown version")),
    };
    if !(512..=MAX_BLOCK).contains(&block) || !block.is_power_of_two() || shift > 31 {
        return Err(bad("CSO: a block size or index shift out of range"));
    }
    if total > crate::plain::MAX_IMAGE {
        return Err(bad("CSO: too big"));
    }
    let blocks = total.div_ceil(block) as usize;
    let mut raw = vec![0u8; (blocks + 1) * 4];
    file.read_exact(&mut raw)?;
    let index = raw
        .as_chunks::<4>()
        .0
        .iter()
        .map(|w| u32::from_le_bytes(*w))
        .collect();
    let pos = 0x18 + raw.len() as u64;
    Ok(Some((
        total,
        Cso {
            file,
            pos,
            kind,
            index,
            shift,
            block,
            total,
            next: 0,
            out: Vec::new(),
            at: 0,
        },
    )))
}

impl<R: Read + Seek> Cso<R> {
    fn decode(&mut self) -> io::Result<()> {
        let i = self.next;
        let (e, end) = (self.index[i], self.index[i + 1]);
        let start = ((e & 0x7FFF_FFFF) as u64) << self.shift;
        let stop = ((end & 0x7FFF_FFFF) as u64) << self.shift;
        let stored = stop
            .checked_sub(start)
            .filter(|&n| n <= self.block + (1 << self.shift) + 64)
            .ok_or_else(|| bad("CSO: a block's place in the index is wrong"))?;
        if self.pos != start {
            self.file.seek(SeekFrom::Start(start))?;
        }
        let mut data = vec![0u8; stored as usize];
        self.file.read_exact(&mut data)?;
        self.pos = stop;
        let want = self.block.min(self.total - i as u64 * self.block) as usize;
        let flag = e & 0x8000_0000 != 0;
        let plain = match self.kind {
            Kind::Cso2 => stored >= self.block,
            _ => flag,
        };
        self.out.clear();
        self.at = 0;
        if plain {
            if data.len() < want {
                return Err(bad("CSO: a plain block is short"));
            }
            self.out.extend_from_slice(&data[..want]);
        } else if self.kind == Kind::Zso || (self.kind == Kind::Cso2 && flag) {
            self.out = lz4(&data, self.block as usize, 1 << self.shift)?;
        } else {
            let inflate = flate2::read::DeflateDecoder::new(&data[..]);
            inflate.take(self.block).read_to_end(&mut self.out)?;
        }
        // The last block may be compressed whole, padding and all.
        if self.out.len() < want || (self.out.len() > want && i + 1 < self.index.len() - 1) {
            return Err(bad("CSO: a block decodes to the wrong size"));
        }
        self.out.truncate(want);
        self.next += 1;
        Ok(())
    }
}

/// An LZ4 block of at most `block` bytes; up to `pad` bytes of alignment
/// after it are tried off one by one (LZ4 needs its exact end).
fn lz4(data: &[u8], block: usize, pad: usize) -> io::Result<Vec<u8>> {
    let mut out = vec![0u8; block];
    for cut in 0..pad.min(data.len()) {
        if cut > 0 && data[data.len() - cut] != 0 {
            break;
        }
        if let Ok(n) = lz4_flex::block::decompress_into(&data[..data.len() - cut], &mut out) {
            out.truncate(n);
            return Ok(out);
        }
    }
    Err(bad("CSO: an LZ4 block doesn't decode"))
}

impl<R: Read + Seek> Read for Cso<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        while self.at == self.out.len() {
            if self.next as u64 * self.block >= self.total {
                return Ok(0);
            }
            self.decode()?;
        }
        let n = buf.len().min(self.out.len() - self.at);
        buf[..n].copy_from_slice(&self.out[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}

impl<R: Read + Seek> crate::gamefile::Forward for Cso<R> {
    fn pass(&mut self, n: u64) -> io::Result<()> {
        let left = (self.out.len() - self.at) as u64;
        if n <= left {
            self.at += n as usize;
            return Ok(());
        }
        // `next` is the block after the one held.
        let to = self.next as u64 * self.block + (n - left);
        self.next = (to / self.block).min((self.index.len() - 1) as u64) as usize;
        (self.out, self.at) = (Vec::new(), 0);
        let into = to % self.block;
        if into > 0 && (self.next as u64 * self.block) < self.total {
            self.decode()?;
            self.at = (into as usize).min(self.out.len());
        }
        Ok(())
    }
}
