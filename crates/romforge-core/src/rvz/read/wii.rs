//! A Wii RVZ's partitions read back as the disc has them: each 64 sectors
//! (2 MiB) of a partition's data from their groups, their hashes made
//! again, the exceptions applied, and every sector encrypted with the
//! title key the file keeps (`wia_part_t`'s `part_key`, already
//! decrypted). No common key is needed.

use std::collections::HashMap;
use std::io::{self, Read, Seek};

use super::{Decoded, MAX_ISO, Rvz, Step, bad, read_at};
use crate::rvz::wii::{BLOCK_SECTORS, Cipher, DATA, HASHES, SECTOR, hashes};
use crate::rvz::{Disc, PART_LEN, be32};

/// An exception list's largest size Dolphin reads (3328 exceptions).
pub(super) const MAX_LIST: usize = 2 + 3328 * 22;

/// A `wia_part_data_t`: sectors on the disc, and their groups.
#[derive(Debug, Clone, Copy)]
struct Pd {
    first: u64,
    n: u64,
    group: u32,
    groups: u32,
}

/// A `wia_part_t`.
#[derive(Clone)]
pub(super) struct Part {
    key: [u8; 16],
    pd: [Pd; 2],
}

/// The `wia_part_t`s, stored plain at `part_off`.
pub(super) fn parts<R: Read + Seek>(file: &mut R, disc: &Disc) -> io::Result<Vec<Part>> {
    let (n, size) = (disc.n_part as usize, disc.part_size as usize);
    if n > 64 || !(PART_LEN as usize..=0x1000).contains(&size) {
        return Err(bad("a partition table out of range"));
    }
    let table = read_at(file, disc.part_off, n * size)?;
    Ok(table
        .chunks_exact(size)
        .map(|p| {
            let pd = |at: usize| Pd {
                first: u64::from(be32(p, at)),
                n: u64::from(be32(p, at + 4)),
                group: be32(p, at + 8),
                groups: be32(p, at + 12),
            };
            Part {
                key: p[..16].try_into().unwrap_or_default(),
                pd: [pd(16), pd(32)],
            }
        })
        .collect())
}

/// Exceptions as (hash offset from a group's first sector, the 20 bytes).
pub(super) type Exceptions = Vec<(usize, [u8; 20])>;

/// Exception lists at the start of `data`: every exception, its offset
/// counted from the group's first sector's hashes, and the bytes they take.
pub(super) fn lists(data: &[u8], lists: usize) -> Option<(Exceptions, usize)> {
    let mut out = Vec::new();
    let mut at = 0;
    for l in 0..lists {
        let n = u16::from_be_bytes(data.get(at..at + 2)?.try_into().ok()?) as usize;
        at += 2;
        for e in data.get(at..at + n * 22)?.as_chunks::<22>().0 {
            let off = usize::from(u16::from_be_bytes([e[0], e[1]]));
            out.push((l * BLOCK_SECTORS * HASHES + off, e[2..].try_into().ok()?));
        }
        at += n * 22;
    }
    Some((out, at))
}

/// Each partition's data as steps of 64 sectors, counted from its first.
pub(super) fn blocks(parts: &[Part], iso_size: u64, plan: &mut Vec<(u64, Step)>) -> io::Result<()> {
    for (i, p) in parts.iter().enumerate() {
        let [a, b] = p.pd;
        // The second segment follows the first, which is whole 2 MiB.
        if a.n > 0 && b.n > 0 && (b.first != a.first + a.n || a.n % BLOCK_SECTORS as u64 != 0) {
            return Err(bad("partition segments that don't follow on"));
        }
        let lo = if a.n > 0 { a.first } else { b.first };
        let hi = if b.n > 0 { b.first + b.n } else { a.first + a.n };
        if hi
            .checked_mul(SECTOR as u64)
            .is_none_or(|end| end > iso_size.min(MAX_ISO))
        {
            return Err(bad("a partition past the image's end"));
        }
        let mut s = lo;
        while s < hi {
            let n = (hi - s).min(BLOCK_SECTORS as u64);
            plan.push((s * SECTOR as u64, Step::Block(i, n as usize)));
            s += n;
        }
    }
    Ok(())
}

impl<R: Read + Seek> Rvz<R> {
    /// The encrypted sectors of partition `part` from `from` (a disc
    /// offset), `sectors` of them.
    pub(super) fn block(
        &mut self,
        cache: &mut HashMap<u32, Decoded>,
        part: usize,
        from: u64,
        sectors: usize,
    ) -> io::Result<Vec<u8>> {
        let chunk = self.disc.chunk;
        if !chunk.is_multiple_of(SECTOR as u64) {
            return Err(bad("a chunk size that isn't whole sectors"));
        }
        let per = chunk / SECTOR as u64;
        let lists = (chunk as usize / (BLOCK_SECTORS * SECTOR)).max(1);
        let p = self
            .parts
            .get(part)
            .cloned()
            .ok_or_else(|| bad("no such partition"))?;
        let base = if p.pd[0].n > 0 {
            p.pd[0].first
        } else {
            p.pd[1].first
        };
        let first = from / SECTOR as u64;
        let mut data = vec![0u8; sectors * DATA];
        let mut touched: Vec<(u32, u64)> = Vec::new();
        for s in first..first + sectors as u64 {
            let pd =
                p.pd.iter()
                    .find(|d| (d.first..d.first + d.n).contains(&s))
                    .ok_or_else(|| bad("a sector no segment holds"))?;
            let idx = (s - pd.first) / per;
            if idx >= u64::from(pd.groups) {
                return Err(bad("a segment with too few groups"));
            }
            let g = pd
                .group
                .checked_add(idx as u32)
                .ok_or_else(|| bad("a group out of range"))?;
            let gfirst = pd.first + idx * per;
            if let std::collections::hash_map::Entry::Vacant(v) = cache.entry(g) {
                let len = per.min(pd.first + pd.n - gfirst) * DATA as u64;
                v.insert(self.decode(g, (gfirst - base) * DATA as u64, len, lists)?);
            }
            if !touched.iter().any(|t| t.0 == g) {
                touched.push((g, gfirst));
            }
            let (_, gd) = &cache[&g];
            let at = ((s - gfirst) * DATA as u64) as usize;
            let to = (s - first) as usize * DATA;
            data[to..to + DATA]
                .copy_from_slice(gd.get(at..at + DATA).ok_or_else(|| bad("a group cut short"))?);
        }
        let mut made = hashes::make(&data, sectors);
        for (g, gfirst) in &touched {
            for (off, h) in &cache[g].0 {
                let (s, at) = (gfirst + (off / HASHES) as u64, off % HASHES);
                if at + 20 > HASHES {
                    return Err(bad("an exception out of range"));
                }
                if (first..first + sectors as u64).contains(&s) {
                    made[(s - first) as usize][at..at + 20].copy_from_slice(h);
                }
            }
        }
        // Groups no later sector needs are let go.
        let end = first + sectors as u64;
        for (g, gfirst) in touched {
            if gfirst + per <= end {
                cache.remove(&g);
            }
        }
        let cipher = Cipher::new(&p.key);
        let mut out = vec![0u8; sectors * SECTOR];
        for (s, (o, h)) in out.chunks_mut(SECTOR).zip(&made).enumerate() {
            cipher.seal_sector(h, &data[s * DATA..(s + 1) * DATA], o);
        }
        Ok(out)
    }
}
