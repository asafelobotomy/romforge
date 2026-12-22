//! Reading an RVZ: its tables, then the ISO it holds, group by group, as a
//! stream (a Wii partition's data 2 MiB at a time: [`wii`]). A group that
//! can't be read, or decodes to the wrong size, is an error, never a short
//! image.

mod wii;

use std::io::{self, Read, Seek, SeekFrom};

use super::{DISC_LEN, Disc, GAMECUBE, Group, HEAD_LEN, MAGIC, Raw, WII, ZSTD, be32, be64};

fn bad(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("RVZ: {what}"))
}

/// An open RVZ.
pub struct Rvz<R> {
    file: R,
    pub iso_size: u64,
    pub disc_type: u32,
    disc: Disc,
    raws: Vec<Raw>,
    groups: Vec<Group>,
    parts: Vec<wii::Part>,
}

/// A group's exceptions, as (hash offset from the group's first sector,
/// the 20 bytes), and its data.
type Decoded = (wii::Exceptions, Vec<u8>);

/// The largest chunk read (Dolphin writes 32 KiB to 2 MiB): sizes in the
/// file are untrusted, so nothing bigger is ever held at once.
const MAX_CHUNK: u64 = 32 << 20;

/// The largest image read (a dual-layer Wii disc is 8.5 GB).
const MAX_ISO: u64 = 16 << 30;

/// Zeros are handed out at most this many at a time.
const ZEROS: u64 = 1 << 20;

/// `len` bytes at `at`. Read as they come, so a length larger than the
/// file is an error without first allocating it.
fn read_at<R: Read + Seek>(f: &mut R, at: u64, len: usize) -> io::Result<Vec<u8>> {
    f.seek(SeekFrom::Start(at))?;
    let mut buf = Vec::with_capacity(len.min(ZEROS as usize));
    f.take(len as u64).read_to_end(&mut buf)?;
    if buf.len() < len {
        return Err(io::Error::from(io::ErrorKind::UnexpectedEof));
    }
    Ok(buf)
}

/// zstd data decoded to at most `limit` bytes.
fn unzstd(data: &[u8], limit: u64) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();
    crate::z3ds::Frames::new(data).take(limit).read_to_end(&mut out)?;
    Ok(out)
}

impl<R: Read + Seek> Rvz<R> {
    /// `file` as an RVZ, `None` when it isn't one.
    pub fn open(mut file: R) -> io::Result<Option<Rvz<R>>> {
        file.seek(SeekFrom::Start(0))?;
        let mut head = [0u8; HEAD_LEN + DISC_LEN];
        if crate::chunks::read_full(&mut file, &mut head)? < head.len() || head[..4] != MAGIC {
            return Ok(None);
        }
        let iso_size = be64(&head, 0x24);
        let disc = Disc::parse(&head[HEAD_LEN..]).ok_or_else(|| bad("a short disc header"))?;
        if disc.compression != ZSTD && disc.compression != 0 {
            return Err(bad("a compression other than zstd"));
        }
        if disc.chunk < 0x8000 || disc.chunk > MAX_CHUNK {
            return Err(bad("a chunk size out of range"));
        }
        if iso_size > MAX_ISO {
            return Err(bad("an image size out of range"));
        }
        // Tables: untrusted counts, so bounded by the sizes they decode to.
        let table = |f: &mut R, off: u64, size: u32, count: u32, len: usize| -> io::Result<Vec<u8>> {
            let want = count as u64 * len as u64;
            if want > 1 << 28 {
                return Err(bad("a table too large"));
            }
            let raw = read_at(f, off, size as usize)?;
            let plain = if disc.compression == ZSTD {
                unzstd(&raw, want)?
            } else {
                raw
            };
            if (plain.len() as u64) < want {
                return Err(bad("a table cut short"));
            }
            Ok(plain)
        };
        let raw = table(&mut file, disc.raw_off, disc.raw_size, disc.n_raw, super::RAW_LEN)?;
        let raws = raw
            .as_chunks::<{ super::RAW_LEN }>()
            .0
            .iter()
            .take(disc.n_raw as usize)
            .map(|r| Raw {
                off: be64(r, 0),
                size: be64(r, 8),
                first_group: be32(r, 16),
                groups: be32(r, 20),
            })
            .collect();
        let g = table(
            &mut file,
            disc.group_off,
            disc.group_size,
            disc.n_groups,
            super::GROUP_LEN,
        )?;
        let groups = g
            .as_chunks::<{ super::GROUP_LEN }>()
            .0
            .iter()
            .take(disc.n_groups as usize)
            .map(|r| Group {
                off4: be32(r, 0),
                size: be32(r, 4),
                packed: be32(r, 8),
            })
            .collect();
        let parts = if disc.disc_type == WII {
            wii::parts(&mut file, &disc)?
        } else {
            Vec::new()
        };
        Ok(Some(Rvz {
            file,
            iso_size,
            disc_type: disc.disc_type,
            disc,
            raws,
            groups,
            parts,
        }))
    }

    /// Group `index`: its `lists` exception lists (a Wii partition's
    /// group has one per 2 MiB, at least one) and `len` bytes of data from
    /// `junk_off` (where its padding counts from).
    fn decode(&mut self, index: u32, junk_off: u64, len: u64, lists: usize) -> io::Result<Decoded> {
        let g = *self
            .groups
            .get(index as usize)
            .ok_or_else(|| bad("a group out of range"))?;
        let size = g.size & !Group::COMPRESSED;
        if len > self.disc.chunk || u64::from(size) > MAX_CHUNK {
            return Err(bad("a group larger than its chunk"));
        }
        if size == 0 {
            return Ok((Vec::new(), vec![0u8; len as usize]));
        }
        let stored = read_at(&mut self.file, u64::from(g.off4) * 4, size as usize)?;
        let compressed = g.size & Group::COMPRESSED != 0;
        let plain = if compressed {
            let limit = if g.packed != 0 { u64::from(g.packed) } else { len };
            unzstd(&stored, limit + (lists * wii::MAX_LIST) as u64)?
        } else {
            stored
        };
        let (ex, used) = wii::lists(&plain, lists).ok_or_else(|| bad("exception lists cut short"))?;
        // Stored plain, the data starts at the next 4 bytes.
        let used = if compressed || lists == 0 {
            used
        } else {
            used.next_multiple_of(4)
        };
        let plain = plain.get(used..).ok_or_else(|| bad("a group cut short"))?;
        let mut out = Vec::with_capacity(len as usize);
        if g.packed != 0 {
            let packed = plain
                .get(..g.packed as usize)
                .ok_or_else(|| bad("packed data cut short"))?;
            super::unpack(packed, junk_off, &mut out, self.disc.chunk as usize)
                .ok_or_else(|| bad("bad packed data"))?;
        } else {
            out = plain.to_vec();
        }
        if (out.len() as u64) < len {
            return Err(bad("a group decodes short"));
        }
        out.truncate(len as usize);
        Ok((ex, out))
    }

    /// The disc's ISO, as a stream of exactly `iso_size` bytes.
    pub fn iso(self) -> io::Result<Iso<R>> {
        if self.disc_type != GAMECUBE && self.disc_type != WII {
            return Err(bad("neither a GameCube nor a Wii disc"));
        }
        // Each raw-data range starts at a multiple of 0x8000 (the first one
        // says 0x80, holding the disc's start too); its groups follow on.
        // Untrusted counts: a range's groups must be in the table (as
        // Dolphin checks), its end is cut at the image's, and the plan
        // never grows past the groups there are or the image needs.
        let mut plan = Vec::new();
        let most =
            (self.groups.len() as u64).min(self.iso_size.div_ceil(self.disc.chunk) + self.raws.len() as u64);
        let mut raws = self.raws.clone();
        raws.sort_by_key(|r| r.off);
        for r in &raws {
            let start = r.off / 0x8000 * 0x8000;
            let end = r
                .off
                .checked_add(r.size)
                .ok_or_else(|| bad("a range out of range"))?
                .min(self.iso_size);
            if r.first_group
                .checked_add(r.groups)
                .is_none_or(|n| n as usize > self.groups.len())
            {
                return Err(bad("a range's groups out of range"));
            }
            for i in 0..r.groups {
                let from = start + u64::from(i) * self.disc.chunk;
                if from >= end {
                    break;
                }
                if plan.len() as u64 >= most {
                    return Err(bad("more groups than the image holds"));
                }
                plan.push((
                    from,
                    Step::Raw(r.first_group + i, (end - from).min(self.disc.chunk)),
                ));
            }
        }
        wii::blocks(&self.parts, self.iso_size, &mut plan)?;
        plan.sort_by_key(|(from, _)| *from);
        Ok(Iso {
            rvz: self,
            cache: std::collections::HashMap::new(),
            plan: plan.into_iter(),
            pos: 0,
            buf: Vec::new(),
            at: 0,
        })
    }
}

/// A piece of the image: a raw-data group (its index and length), or a
/// Wii partition's 64 sectors or fewer (its index, the sectors).
#[derive(Clone, Copy)]
enum Step {
    Raw(u32, u64),
    Block(usize, usize),
}

/// The ISO an RVZ holds; ranges no group covers read as zeros.
pub struct Iso<R> {
    rvz: Rvz<R>,
    /// Groups decoded for a Wii partition's 2 MiB that later ones need too.
    cache: std::collections::HashMap<u32, Decoded>,
    plan: std::vec::IntoIter<(u64, Step)>,
    pos: u64,
    buf: Vec<u8>,
    at: usize,
}

impl<R: Read + Seek> crate::gamefile::Forward for Iso<R> {
    /// The groups that end before the place wanted aren't decoded.
    fn pass(&mut self, n: u64) -> io::Result<()> {
        let left = (self.buf.len() - self.at) as u64;
        self.pos = self.pos.saturating_add(n);
        if n <= left {
            self.at += n as usize;
            return Ok(());
        }
        (self.buf, self.at) = (Vec::new(), 0);
        while self
            .plan
            .as_slice()
            .get(1)
            .is_some_and(|(from, _)| *from <= self.pos)
        {
            self.plan.next();
        }
        Ok(())
    }
}

impl<R: Read + Seek> Read for Iso<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let size = self.rvz.iso_size;
        while self.at >= self.buf.len() {
            if self.pos >= size {
                return Ok(0);
            }
            let (data, from) = match self.plan.as_slice().first().copied() {
                Some((from, step)) if from <= self.pos => {
                    self.plan.next();
                    let data = match step {
                        Step::Raw(g, len) => self.rvz.decode(g, from, len, 0)?.1,
                        Step::Block(part, sectors) => self.rvz.block(&mut self.cache, part, from, sectors)?,
                    };
                    (data, from)
                }
                next => {
                    let until = next.map_or(size, |(f, _)| f).min(size).min(self.pos + ZEROS);
                    (vec![0u8; (until - self.pos) as usize], self.pos)
                }
            };
            // The disc's first 0x80 bytes are kept in the header too.
            let mut data = data;
            if from < 0x80 {
                let n = (0x80 - from as usize).min(data.len());
                data[..n].copy_from_slice(&self.rvz.disc.dhead[from as usize..from as usize + n]);
            }
            self.at = (self.pos - from) as usize;
            self.buf = data;
        }
        let n = (self.buf.len() - self.at)
            .min(out.len())
            .min((size - self.pos) as usize);
        out[..n].copy_from_slice(&self.buf[self.at..self.at + n]);
        self.at += n;
        self.pos += n as u64;
        Ok(n)
    }
}
