//! A Wii disc's partitions, read once from the start of the image as a
//! stream (an archive member can't seek): the partition tables, each
//! partition's header and title key, and, decrypted from its first
//! sectors, where its data's files are (for RVZ's packing of the padding
//! between them).

use std::io::{self, Read};

use super::{Cipher, DATA, Keys, SECTOR, hashes};

/// The disc's start held to read the partition tables: they are at 0x40000.
const HEAD: usize = 0x50000;
/// Partition data decrypted at most to find its files: an FST further in
/// leaves that partition's padding as it is.
const MOST: u64 = 64 << 20;

/// One partition, its offsets on the disc.
#[derive(Clone)]
pub struct Partition {
    /// Its header (ticket, TMD, certificates, H3), stored as it is.
    pub start: u64,
    pub data_start: u64,
    pub data_end: u64,
    /// The end of `wia_part_t`'s first segment: the FST's end rounded up
    /// to 2 MiB of sectors, as wit and Dolphin split it.
    pub split: u64,
    pub key: [u8; 16],
    /// Padding between files, in its data's offsets (hashes not counted).
    pub gaps: Vec<(u64, u64)>,
}

fn bad(what: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.into())
}

fn be32(b: &[u8], at: usize) -> u64 {
    u64::from(u32::from_be_bytes(b[at..at + 4].try_into().unwrap_or_default()))
}

/// Read up to `to`, from `pos`, into nothing.
fn skip(src: &mut impl Read, pos: &mut u64, to: u64) -> io::Result<()> {
    let n = io::copy(&mut src.take(to - *pos), &mut io::sink())?;
    *pos += n;
    if *pos < to {
        return Err(io::Error::from(io::ErrorKind::UnexpectedEof));
    }
    Ok(())
}

fn exact(src: &mut impl Read, pos: &mut u64, buf: &mut [u8]) -> io::Result<()> {
    src.read_exact(buf)?;
    *pos += buf.len() as u64;
    Ok(())
}

/// The partitions of the Wii disc `src` reads (`size` bytes, from its
/// start), sorted, with their title keys from `keys`.
pub fn read(src: &mut impl Read, size: u64, keys: &Keys) -> io::Result<Vec<Partition>> {
    let mut head = vec![0u8; HEAD];
    let mut pos = 0u64;
    exact(src, &mut pos, &mut head).map_err(|_| bad("too small for a Wii disc"))?;
    if head[0x18..0x1C] != super::MAGIC {
        return Err(bad("not a Wii disc"));
    }
    let mut table = Vec::new();
    for t in 0..4 {
        let (count, at) = (be32(&head, 0x40000 + t * 8), be32(&head, 0x40004 + t * 8) << 2);
        if count > 64 || at + count * 8 > HEAD as u64 {
            return Err(bad("a partition table out of range"));
        }
        for i in 0..count as usize {
            table.push(be32(&head, at as usize + i * 8) << 2);
        }
    }
    table.sort_unstable();
    if table.is_empty() {
        return Err(bad("no partitions"));
    }
    let mut out: Vec<Partition> = Vec::new();
    for (n, &start) in table.iter().enumerate() {
        if start < pos || !start.is_multiple_of(SECTOR as u64) {
            return Err(bad("partitions that overlap"));
        }
        skip(src, &mut pos, start)?;
        let mut ph = [0u8; 0x2C0];
        exact(src, &mut pos, &mut ph)?;
        let data_start = start + (be32(&ph, 0x2B8) << 2);
        let data_end = data_start + (be32(&ph, 0x2BC) << 2);
        let next = table.get(n + 1).copied().unwrap_or(size);
        if data_start < pos
            || !data_start.is_multiple_of(SECTOR as u64)
            || !(data_end - data_start).is_multiple_of(SECTOR as u64)
            || data_end > next
            || data_end == data_start
        {
            return Err(bad("a partition's data out of range"));
        }
        let key = super::title_key(&ph, keys).map_err(bad)?;
        skip(src, &mut pos, data_start)?;
        let (split, gaps) = files(src, &mut pos, &key, data_start, data_end)?;
        out.push(Partition {
            start,
            data_start,
            data_end,
            split,
            key,
            gaps,
        });
    }
    Ok(out)
}

/// The first segment's end and the padding between files, from the
/// partition's first sectors, which `src` is at.
fn files(
    src: &mut impl Read,
    pos: &mut u64,
    key: &[u8; 16],
    data_start: u64,
    data_end: u64,
) -> io::Result<(u64, Vec<(u64, u64)>)> {
    let cipher = Cipher::new(key);
    let sectors = (data_end - data_start) / SECTOR as u64;
    let size = sectors * DATA as u64;
    let mut sector = vec![0u8; SECTOR];
    let mut hashes = [0u8; super::HASHES];
    let mut data = vec![0u8; DATA];
    let mut plain = Vec::new();
    let mut read_to = |plain: &mut Vec<u8>, end: u64| -> io::Result<()> {
        while (plain.len() as u64) < end {
            exact(src, pos, &mut sector)?;
            cipher.open_sector(&sector, &mut hashes, &mut data);
            if plain.is_empty() && !hashes::h0_matches(&hashes, &data) {
                return Err(bad(
                    "the Wii common key doesn't decrypt this disc (its hashes don't match)",
                ));
            }
            plain.extend_from_slice(&data);
        }
        Ok(())
    };
    read_to(&mut plain, 0x440)?;
    let at = |n: usize| be32(&plain, n) << 2;
    let (dol, fst, fst_len) = (at(0x420), at(0x424), at(0x428));
    let fst_end = fst.saturating_add(fst_len);
    let split = if fst_end > size {
        data_end
    } else {
        (data_start + super::to_raw(fst_end).next_multiple_of(0x20_0000)).min(data_end)
    };
    let need = fst_end.max(dol.saturating_add(0x100)).max(0x2460);
    if need > size.min(MOST) {
        return Ok((split, Vec::new()));
    }
    read_to(&mut plain, need)?;
    let ranges = crate::rvz::gc::data_ranges(&mut &plain[..], size, 2)?;
    Ok((split, crate::rvz::write::gaps(&ranges, size)))
}
