//! Writing a Wii disc as RVZ, laid out as Dolphin and nod lay it out:
//! the disc before, between and after the partitions' data as raw-data
//! ranges (each partition's header its own range), and each partition's
//! data in two segments split at its FST's end ([`super::layout`]). The
//! data is read 64 sectors (2 MiB) at a time, decrypted, its hashes made
//! again and compared with the disc's: what differs is kept as exceptions
//! in the group of its sectors, so the disc comes back byte for byte.

use std::io::{self, Read, Seek, Write};

use super::layout::{self, Partition};
use super::{BLOCK_SECTORS, Cipher, DATA, HASHES, Keys, SECTOR, hashes};
use crate::rvz::write::{CHUNK, Sink, encode};
use crate::rvz::{PART_LEN, Raw, WII};

/// Sectors in a group.
const PER_GROUP: usize = CHUNK as usize / SECTOR;

/// A piece of the disc, in order: a raw-data group, or 64 sectors of a
/// partition's data (their groups).
enum Unit {
    Raw { off: u64, len: usize },
    Block { part: usize, at: u64, sectors: usize },
}

impl Unit {
    fn len(&self) -> usize {
        match self {
            Unit::Raw { len, .. } => *len,
            Unit::Block { sectors, .. } => sectors * SECTOR,
        }
    }
}

/// The groups of 64 sectors at `at` of partition `p`.
fn block(p: &Partition, at: u64, sectors: usize, disc: &[u8]) -> io::Result<Vec<Vec<u8>>> {
    let cipher = Cipher::new(&p.key);
    let mut data = vec![0u8; sectors * DATA];
    let mut theirs = vec![[0u8; HASHES]; sectors];
    for (s, (h, d)) in theirs.iter_mut().zip(data.chunks_mut(DATA)).enumerate() {
        cipher.open_sector(&disc[s * SECTOR..(s + 1) * SECTOR], h, d);
    }
    let made = hashes::make(&data, sectors);
    let first = (at - p.data_start) / SECTOR as u64;
    (0..sectors.div_ceil(PER_GROUP))
        .map(|g| {
            let (a, b) = (g * PER_GROUP, ((g + 1) * PER_GROUP).min(sectors));
            let ex = hashes::exceptions(&made[a..b], &theirs[a..b], 0);
            let off = (first + a as u64) * DATA as u64;
            encode(off, &data[a * DATA..b * DATA], &p.gaps, &hashes::list_bytes(&ex))
        })
        .collect()
}

/// Write the Wii disc `open` reads (`size` bytes, opened twice: for its
/// partitions, then its data) as RVZ into `out`, from its start. Each
/// partition's title key comes from `keys`; without the one it needs, or
/// with a wrong one, nothing is written.
pub fn write<S: Read>(
    open: impl Fn() -> io::Result<S>,
    size: u64,
    keys: &Keys,
    threads: usize,
    out: &mut (impl Write + Seek),
) -> io::Result<()> {
    let parts = layout::read(&mut open()?, size, keys)?;
    let mut raws: Vec<Raw> = Vec::new();
    let mut table = Vec::with_capacity(parts.len() * PART_LEN as usize);
    let mut units = Vec::new();
    let mut group = 0u32;
    let mut raw = |from: u64, to: u64, units: &mut Vec<Unit>, group: &mut u32| {
        if to <= from {
            return;
        }
        let base = from / SECTOR as u64 * SECTOR as u64;
        let n = (to - base).div_ceil(CHUNK);
        raws.push(Raw {
            off: from,
            size: to - from,
            first_group: *group,
            groups: n as u32,
        });
        for i in 0..n {
            let off = base + i * CHUNK;
            units.push(Unit::Raw {
                off,
                len: (to - off).min(CHUNK) as usize,
            });
        }
        *group += n as u32;
    };
    let mut prev = 0x80;
    for (i, p) in parts.iter().enumerate() {
        raw(prev, p.start, &mut units, &mut group);
        raw(p.start, p.data_start, &mut units, &mut group);
        table.extend_from_slice(&p.key);
        for (a, b) in [(p.data_start, p.split), (p.split, p.data_end)] {
            let n = (b - a).div_ceil(CHUNK) as u32;
            for v in [
                (a / SECTOR as u64) as u32,
                ((b - a) / SECTOR as u64) as u32,
                group,
                n,
            ] {
                table.extend_from_slice(&v.to_be_bytes());
            }
            group += n;
            let mut at = a;
            while at < b {
                let sectors = ((b - at) / SECTOR as u64).min(BLOCK_SECTORS as u64) as usize;
                units.push(Unit::Block { part: i, at, sectors });
                at += (sectors * SECTOR) as u64;
            }
        }
        prev = p.data_end;
    }
    raw(prev, size, &mut units, &mut group);

    let mut sink = Sink::new(out)?;
    let mut src = open()?;
    let mut dhead = [0u8; 0x80];
    let mut units = units.into_iter().peekable();
    let threads = threads.max(1);
    while units.peek().is_some() {
        let mut batch = Vec::with_capacity(threads * 2);
        for u in units.by_ref().take(threads * 2) {
            let mut buf = vec![0u8; u.len()];
            src.read_exact(&mut buf)?;
            if let Unit::Raw { off: 0, .. } = u {
                dhead.copy_from_slice(&buf[..0x80]);
            }
            batch.push((u, buf));
        }
        let mut done: Vec<io::Result<Vec<Vec<u8>>>> = Vec::with_capacity(batch.len());
        crate::parallel::map_ordered(
            batch,
            threads,
            |(u, buf)| match u {
                Unit::Raw { off, .. } => encode(off, &buf, &[], &[]).map(|e| vec![e]),
                Unit::Block { part, at, sectors } => block(&parts[part], at, sectors, &buf),
            },
            |_, r| done.push(r),
        );
        for r in done {
            for enc in r? {
                sink.put(&enc)?;
            }
        }
    }
    if sink.groups.len() != group as usize {
        return Err(io::Error::other("RVZ: the groups written don't add up"));
    }
    sink.finish(WII, size, &dhead, &table, &raws)
}
