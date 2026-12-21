//! ECM (Neill Corlett's Error Code Modeler): a CD image with each data
//! sector's sync, EDC and ECC left out, rebuilt on reading. After "ECM\0",
//! records of a type and a count: 0 is that many literal bytes, 1 to 3
//! that many Mode 1, Mode 2 Form 1 or Form 2 sectors. The last record
//! (type 0, count 2^32) is followed by the EDC of the whole image, which
//! the reader checks.

use std::io::{self, Read, Seek, SeekFrom};

use super::bad;
use super::ecc::{self, MODE2, SECTOR, edc};

const MAGIC: &[u8; 4] = b"ECM\0";

/// One record: its type and count, `None` at the end.
fn record(r: &mut impl Read) -> io::Result<Option<(u8, u64)>> {
    let mut byte = || -> io::Result<u8> {
        let mut b = [0u8];
        r.read_exact(&mut b)?;
        Ok(b[0])
    };
    let mut c = byte()?;
    let kind = c & 3;
    let mut count = ((c >> 2) & 0x1F) as u64;
    let mut bits = 5;
    while c & 0x80 != 0 {
        if bits > 31 {
            return Err(bad("ECM: a count longer than 32 bits"));
        }
        c = byte()?;
        count |= ((c & 0x7F) as u64) << bits;
        bits += 7;
    }
    if count == 0xFFFF_FFFF {
        return Ok(None);
    }
    let count = count + 1;
    if count >= 1 << 31 {
        return Err(bad("ECM: a count of 2^31 or more"));
    }
    Ok(Some((kind, count)))
}

/// Bytes a record takes in the file and gives back, per unit.
fn sizes(kind: u8) -> (u64, u64) {
    match kind {
        0 => (1, 1),
        1 => (3 + 2048, SECTOR as u64),
        2 => (4 + 2048, MODE2 as u64),
        _ => (4 + 2324, MODE2 as u64),
    }
}

fn magic(r: &mut impl Read) -> io::Result<()> {
    let mut m = [0u8; 4];
    r.read_exact(&mut m)?;
    if &m != MAGIC {
        return Err(bad("ECM: no magic"));
    }
    Ok(())
}

/// The size of the image, from the records alone (their data skipped).
pub fn size<R: Read + Seek>(mut r: R) -> io::Result<u64> {
    magic(&mut r)?;
    let mut total = 0u64;
    while let Some((kind, count)) = record(&mut r)? {
        let (stored, given) = sizes(kind);
        r.seek(SeekFrom::Current((stored * count) as i64))?;
        total = total
            .checked_add(given * count)
            .ok_or_else(|| bad("ECM: too big"))?;
    }
    Ok(total)
}

/// The image, rebuilt as it is read.
pub struct Ecm<R> {
    file: R,
    /// The current record's type and units left in it.
    left: Option<(u8, u64)>,
    out: Vec<u8>,
    at: usize,
    edc: u32,
    done: bool,
}

impl<R: Read> Ecm<R> {
    pub fn new(mut file: R) -> io::Result<Ecm<R>> {
        magic(&mut file)?;
        Ok(Ecm {
            file,
            left: None,
            out: Vec::new(),
            at: 0,
            edc: 0,
            done: false,
        })
    }

    /// The next piece of the image into `out`; false at the end.
    fn next(&mut self) -> io::Result<bool> {
        let (kind, count) = match self.left {
            Some(l) if l.1 > 0 => l,
            _ => match record(&mut self.file)? {
                Some(l) => l,
                None => {
                    let mut stored = [0u8; 4];
                    self.file.read_exact(&mut stored)?;
                    if u32::from_le_bytes(stored) != self.edc {
                        return Err(bad("ECM: the image's EDC doesn't match"));
                    }
                    return Ok(false);
                }
            },
        };
        self.out.clear();
        self.at = 0;
        let taken = if kind == 0 {
            let n = count.min(64 * 1024);
            (&mut self.file).take(n).read_to_end(&mut self.out)?;
            if self.out.len() as u64 != n {
                return Err(io::Error::from(io::ErrorKind::UnexpectedEof));
            }
            n
        } else {
            let mut stored = [0u8; 4 + 2324];
            let len = sizes(kind).0 as usize;
            self.file.read_exact(&mut stored[..len])?;
            match kind {
                1 => self
                    .out
                    .extend_from_slice(&ecc::mode1(&stored[..3], &stored[3..len])),
                2 => self
                    .out
                    .extend_from_slice(&ecc::mode2_form1(&stored[..4], &stored[4..len])),
                _ => self
                    .out
                    .extend_from_slice(&ecc::mode2_form2(&stored[..4], &stored[4..len])),
            }
            1
        };
        self.left = Some((kind, count - taken));
        self.edc = edc(self.edc, &self.out);
        Ok(true)
    }
}

impl<R: Read> Read for Ecm<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        while self.at == self.out.len() {
            if self.done || !self.next()? {
                self.done = true;
                return Ok(0);
            }
        }
        let n = buf.len().min(self.out.len() - self.at);
        buf[..n].copy_from_slice(&self.out[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}
