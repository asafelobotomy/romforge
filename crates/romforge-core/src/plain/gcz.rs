//! Dolphin's GCZ (GameCube and Wii): a 32-byte header (magic, type, the
//! compressed data's size, the image's size, block size, block count),
//! then a u64 per block (where it starts in the data; top bit: stored
//! plain) and an Adler-32 per block, then the blocks, each zlib or plain.

use std::io::{self, Read, Seek, SeekFrom};

use super::bad;

pub const MAGIC: u32 = 0xB10B_C001;

const PLAIN: u64 = 1 << 63;

/// The largest block read (Dolphin writes 16 KiB to 128 KiB).
const MAX_BLOCK: u64 = 1 << 22;

pub struct Gcz<R> {
    file: R,
    pos: u64,
    data: u64,
    end: u64,
    pointers: Vec<u64>,
    block: u64,
    total: u64,
    next: usize,
    out: Vec<u8>,
    at: usize,
}

pub fn open<R: Read + Seek>(mut file: R) -> io::Result<Option<(u64, Gcz<R>)>> {
    let mut h = [0u8; 32];
    file.read_exact(&mut h)?;
    let le64 = |at: usize| u64::from_le_bytes(h[at..at + 8].try_into().unwrap_or_default());
    let le32 = |at: usize| u32::from_le_bytes(h[at..at + 4].try_into().unwrap_or_default()) as u64;
    if le32(0) as u32 != MAGIC {
        return Ok(None);
    }
    let (compressed, total, block, blocks) = (le64(8), le64(16), le32(24), le32(28));
    if !(512..=MAX_BLOCK).contains(&block)
        || total > crate::plain::MAX_IMAGE
        || blocks != total.div_ceil(block)
    {
        return Err(bad("GCZ: a block size or count out of range"));
    }
    let mut raw = vec![0u8; blocks as usize * 8];
    file.read_exact(&mut raw)?;
    let pointers = raw
        .as_chunks::<8>()
        .0
        .iter()
        .map(|w| u64::from_le_bytes(*w))
        .collect();
    let data = 32 + 12 * blocks;
    Ok(Some((
        total,
        Gcz {
            file,
            pos: 32 + raw.len() as u64,
            data,
            end: compressed,
            pointers,
            block,
            total,
            next: 0,
            out: Vec::new(),
            at: 0,
        },
    )))
}

impl<R: Read + Seek> Gcz<R> {
    fn decode(&mut self) -> io::Result<()> {
        let i = self.next;
        let p = self.pointers[i];
        let start = p & !PLAIN;
        let stop = self.pointers.get(i + 1).map_or(self.end, |q| q & !PLAIN);
        let stored = stop
            .checked_sub(start)
            .filter(|&n| n <= self.block + 4096)
            .ok_or_else(|| bad("GCZ: a block's place in the table is wrong"))?;
        let at = self.data + start;
        if self.pos != at {
            self.file.seek(SeekFrom::Start(at))?;
        }
        let mut data = vec![0u8; stored as usize];
        self.file.read_exact(&mut data)?;
        self.pos = at + stored;
        let want = self.block.min(self.total - i as u64 * self.block) as usize;
        self.out.clear();
        self.at = 0;
        if p & PLAIN != 0 {
            self.out.extend_from_slice(&data);
        } else {
            flate2::read::ZlibDecoder::new(&data[..])
                .take(self.block)
                .read_to_end(&mut self.out)?;
        }
        // Dolphin compresses the last block whole, padded with zeros.
        if self.out.len() < want || (self.out.len() > want && i + 1 < self.pointers.len()) {
            return Err(bad("GCZ: a block decodes to the wrong size"));
        }
        self.out.truncate(want);
        self.next += 1;
        Ok(())
    }
}

impl<R: Read + Seek> Read for Gcz<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        while self.at == self.out.len() {
            if self.next >= self.pointers.len() {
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

impl<R: Read + Seek> crate::gamefile::Forward for Gcz<R> {
    fn pass(&mut self, n: u64) -> io::Result<()> {
        let left = (self.out.len() - self.at) as u64;
        if n <= left {
            self.at += n as usize;
            return Ok(());
        }
        // `next` is the block after the one held.
        let to = self.next as u64 * self.block + (n - left);
        self.next = (to / self.block).min(self.pointers.len() as u64) as usize;
        (self.out, self.at) = (Vec::new(), 0);
        let into = to % self.block;
        if into > 0 && (self.next as u64 * self.block) < self.total {
            self.decode()?;
            self.at = (into as usize).min(self.out.len());
        }
        Ok(())
    }
}
