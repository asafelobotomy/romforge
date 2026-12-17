//! A Wii partition's hashes, made again from its data (wiibrew, "Wii
//! disc"), and the differences RVZ keeps from the disc's own
//! (`wia_except_list_t`).
//!
//! Each sector's 0x400 bytes of hashes: H0 (0x000, 31 SHA-1s, one per
//! 0x400 bytes of the sector's data), H1 (0x280, the SHA-1s of the H0s of
//! the eight sectors in its subgroup), H2 (0x340, the SHA-1s of the H1s of
//! the eight subgroups in its 64 sectors), zeros between them. Sectors
//! missing at a partition's end count as zeros.

use sha1::{Digest, Sha1};

use super::{BLOCK_SECTORS, DATA, HASHES};

pub type Block = [u8; HASHES];

const H0_LEN: usize = 31 * 20;
const H1_AT: usize = 0x280;
const H1_LEN: usize = 8 * 20;
const H2_AT: usize = 0x340;

/// The 20-byte places an exception may replace: each hash, and the padding
/// between them (a 32-byte gap as two overlapping places, as Dolphin
/// writes it).
fn places() -> impl Iterator<Item = usize> {
    (0..31)
        .map(|i| i * 20)
        .chain([H0_LEN])
        .chain((0..8).map(|i| H1_AT + i * 20))
        .chain([0x320, 0x32C])
        .chain((0..8).map(|i| H2_AT + i * 20))
        .chain([0x3E0, 0x3EC])
}

fn sha1(data: &[u8]) -> [u8; 20] {
    Sha1::digest(data).into()
}

#[cfg(test)]
pub(crate) fn sha1_of(data: &[u8]) -> [u8; 20] {
    sha1(data)
}

/// The hashes of `sectors` sectors of `data` (`sectors * DATA` bytes, or
/// fewer: the rest is zeros) at the start of a 64-sector block.
pub fn make(data: &[u8], sectors: usize) -> Vec<Block> {
    let zero = [0u8; 0x400];
    let mut h0 = vec![[0u8; H0_LEN]; BLOCK_SECTORS];
    for (s, h) in h0.iter_mut().enumerate() {
        for (i, slot) in h.as_chunks_mut::<20>().0.iter_mut().enumerate() {
            let at = s * DATA + i * 0x400;
            *slot = sha1(data.get(at..at + 0x400).unwrap_or(&zero));
        }
    }
    let h1: Vec<[u8; H1_LEN]> = h0
        .chunks(8)
        .map(|sub| {
            let mut t = [0u8; H1_LEN];
            for (slot, h) in t.as_chunks_mut::<20>().0.iter_mut().zip(sub) {
                *slot = sha1(h);
            }
            t
        })
        .collect();
    let mut h2 = [0u8; H1_LEN];
    for (slot, h) in h2.as_chunks_mut::<20>().0.iter_mut().zip(&h1) {
        *slot = sha1(h);
    }
    (0..sectors.min(BLOCK_SECTORS))
        .map(|s| {
            let mut b = [0u8; HASHES];
            b[..H0_LEN].copy_from_slice(&h0[s]);
            b[H1_AT..H1_AT + H1_LEN].copy_from_slice(&h1[s / 8]);
            b[H2_AT..H2_AT + H1_LEN].copy_from_slice(&h2);
            b
        })
        .collect()
}

/// Whether a sector's H0 hashes are its data's: the check that its key is
/// right.
pub fn h0_matches(hashes: &Block, data: &[u8]) -> bool {
    data.len() == DATA
        && hashes[..H0_LEN]
            .as_chunks::<20>()
            .0
            .iter()
            .zip(data.as_chunks::<0x400>().0)
            .all(|(h, d)| *h == sha1(d))
}

/// Where `disc` differs from `made`, as (offset, the disc's 20 bytes),
/// offsets counted from `first` sector's hashes (0x400 per sector).
pub fn exceptions(made: &[Block], disc: &[Block], first: usize) -> Vec<(u16, [u8; 20])> {
    let mut out = Vec::new();
    for (s, (m, d)) in made.iter().zip(disc).enumerate() {
        if m == d {
            continue;
        }
        for at in places() {
            if m[at..at + 20] != d[at..at + 20] {
                let off = (first + s) * HASHES + at;
                out.push((off as u16, d[at..at + 20].try_into().unwrap_or_default()));
            }
        }
    }
    out
}

/// A `wia_except_list_t`.
pub fn list_bytes(ex: &[(u16, [u8; 20])]) -> Vec<u8> {
    let mut out = Vec::with_capacity(2 + ex.len() * 22);
    out.extend_from_slice(&(ex.len() as u16).to_be_bytes());
    for (off, h) in ex {
        out.extend_from_slice(&off.to_be_bytes());
        out.extend_from_slice(h);
    }
    out
}
