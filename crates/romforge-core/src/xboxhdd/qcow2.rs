//! Reading a qcow2 image (QEMU's format, the one xemu's hard disk is in),
//! read-only, one guest offset at a time: the header, the L1 table, an L2
//! entry per cluster, then the cluster itself. Unallocated and zero
//! clusters read as zeros; compressed ones (`qemu-img convert -c`) are
//! inflated, with deflate (raw, as QEMU writes it) or zstd. Refused: a
//! backing file, encryption, an external data file and extended L2
//! entries, none of which xemu's images use. Layout from QEMU's
//! `docs/interop/qcow2.txt`.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use super::{read_exact_at, read_up_to};
use crate::Error;

mod write;

const MAGIC: &[u8; 4] = b"QFI\xfb";
/// Bits 9 to 55 of an L1 or L2 entry: a host offset.
const OFFSET: u64 = 0x00ff_ffff_ffff_fe00;
const COMPRESSED: u64 = 1 << 62;
/// An L1 or L2 entry whose cluster is used only here (refcount 1).
const COPIED: u64 = 1 << 63;
/// A standard L2 entry reading as zeros (version 3).
const ZERO: u64 = 1;
/// Incompatible features romforge can't read: external data file (2) and
/// extended L2 entries (4). Dirty (0) and corrupt (1) still read; the
/// compression type (3) is read from the header.
const UNREADABLE: u64 = (1 << 2) | (1 << 4);

fn bad(why: impl Into<String>) -> Error {
    Error::Launch(format!("not a readable qcow2 image: {}", why.into()))
}

fn be32(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes(b[at..at + 4].try_into().unwrap_or_default())
}

fn be64(b: &[u8], at: usize) -> u64 {
    u64::from_be_bytes(b[at..at + 8].try_into().unwrap_or_default())
}

/// An open qcow2 image.
#[derive(Debug)]
pub struct Qcow2 {
    file: File,
    cluster_bits: u32,
    /// The guest disk's size in bytes.
    size: u64,
    l1: Vec<u64>,
    zstd: bool,
    /// What writing needs ([`write`]).
    meta: Meta,
}

/// The header fields only writing uses.
#[derive(Debug, Clone, Copy)]
struct Meta {
    version: u32,
    incompatible: u64,
    autoclear: u64,
    refcount_order: u32,
    refcount_table_at: u64,
    refcount_table_clusters: u32,
    snapshots: u32,
    l1_at: u64,
    /// Where the next new host cluster goes (writing only).
    end: u64,
}

/// Whether `path` starts like a qcow2 image.
pub fn is_qcow2(path: &Path) -> bool {
    let mut magic = [0; 4];
    File::open(path)
        .and_then(|mut f| f.read_exact(&mut magic))
        .is_ok()
        && &magic == MAGIC
}

impl Qcow2 {
    pub fn open(path: &Path) -> Result<Self, Error> {
        Self::from_file(File::open(path)?)
    }

    fn from_file(file: File) -> Result<Self, Error> {
        let mut h = [0u8; 112];
        let got = read_up_to(&file, &mut h, 0)?;
        if got < 72 || &h[..4] != MAGIC {
            return Err(bad("no qcow2 header"));
        }
        let version = be32(&h, 4);
        if !(2..=3).contains(&version) {
            return Err(bad(format!("version {version}")));
        }
        if be64(&h, 8) != 0 {
            return Err(bad("it has a backing file"));
        }
        let cluster_bits = be32(&h, 20);
        if !(9..=21).contains(&cluster_bits) {
            return Err(bad(format!("cluster bits {cluster_bits}")));
        }
        if be32(&h, 32) != 0 {
            return Err(bad("it is encrypted"));
        }
        let mut zstd = false;
        let (mut incompatible, mut autoclear, mut refcount_order) = (0, 0, 4);
        if version == 3 {
            if got < 104 {
                return Err(bad("short header"));
            }
            incompatible = be64(&h, 72);
            autoclear = be64(&h, 88);
            refcount_order = be32(&h, 96);
            if incompatible & UNREADABLE != 0 {
                return Err(bad("it uses an external data file or extended L2 entries"));
            }
            if incompatible & (1 << 3) != 0 {
                let header_len = be32(&h, 100) as usize;
                match (header_len > 104 && got > 104).then(|| h[104]) {
                    Some(0) => {}
                    Some(1) => zstd = true,
                    other => return Err(bad(format!("compression type {other:?}"))),
                }
            }
        }
        let size = be64(&h, 24);
        let (l1_size, l1_at) = (be32(&h, 36) as usize, be64(&h, 40));
        // An L1 entry maps (cluster size / 8) clusters.
        let per_l1 = 1u64 << (2 * cluster_bits - 3);
        if (l1_size as u64) < size.div_ceil(per_l1) || l1_size > 1 << 22 {
            return Err(bad("its L1 table doesn't cover the disk"));
        }
        let mut raw = vec![0u8; l1_size * 8];
        read_exact_at(&file, &mut raw, l1_at)?;
        let l1 = raw
            .as_chunks::<8>()
            .0
            .iter()
            .map(|c| u64::from_be_bytes(*c))
            .collect();
        let meta = Meta {
            version,
            incompatible,
            autoclear,
            refcount_order,
            refcount_table_at: be64(&h, 48),
            refcount_table_clusters: be32(&h, 56),
            snapshots: be32(&h, 60),
            l1_at,
            end: 0,
        };
        Ok(Self {
            file,
            cluster_bits,
            size,
            l1,
            zstd,
            meta,
        })
    }

    /// The guest disk's size in bytes.
    pub fn size(&self) -> u64 {
        self.size
    }

    fn cluster_size(&self) -> u64 {
        1 << self.cluster_bits
    }

    /// The L2 entry of the guest cluster holding `at` (0: unallocated).
    fn l2_entry(&self, at: u64) -> Result<u64, Error> {
        let per_l2 = self.cluster_size() / 8;
        let cluster = at >> self.cluster_bits;
        let l1 = self.l1.get((cluster / per_l2) as usize).copied().unwrap_or(0);
        let table = l1 & OFFSET;
        if table == 0 {
            return Ok(0);
        }
        let mut e = [0u8; 8];
        read_exact_at(&self.file, &mut e, table + (cluster % per_l2) * 8)?;
        Ok(u64::from_be_bytes(e))
    }

    /// Read `buf.len()` bytes of the guest disk from `at`.
    pub fn read_at(&self, mut at: u64, mut buf: &mut [u8]) -> Result<(), Error> {
        if at.checked_add(buf.len() as u64).is_none_or(|end| end > self.size) {
            return Err(bad("a read past the end of the disk"));
        }
        let cs = self.cluster_size();
        while !buf.is_empty() {
            let within = at % cs;
            let n = buf.len().min((cs - within) as usize);
            let (part, rest) = buf.split_at_mut(n);
            let entry = self.l2_entry(at)?;
            if entry & COMPRESSED != 0 {
                let cluster = self.inflate(entry)?;
                part.copy_from_slice(&cluster[within as usize..within as usize + n]);
            } else if entry & OFFSET == 0 || entry & ZERO != 0 {
                part.fill(0);
            } else {
                read_exact_at(&self.file, part, (entry & OFFSET) + within)?;
            }
            at += n as u64;
            buf = rest;
        }
        Ok(())
    }

    /// The whole guest cluster of a compressed L2 entry.
    fn inflate(&self, entry: u64) -> Result<Vec<u8>, Error> {
        let x = 62 - (self.cluster_bits - 8);
        let host = entry & ((1u64 << x) - 1);
        let sectors = (entry & ((1u64 << 62) - 1)) >> x;
        let len = (sectors + 1) * 512 - (host & 511);
        let mut packed = vec![0u8; len as usize];
        // The last compressed cluster may end before its last sector does.
        let got = read_up_to(&self.file, &mut packed, host)?;
        packed.truncate(got);
        let cs = self.cluster_size() as usize;
        let mut out = Vec::with_capacity(cs);
        let read = if self.zstd {
            ruzstd::decoding::StreamingDecoder::new(packed.as_slice())
                .map_err(|e| bad(format!("zstd: {e}")))?
                .take(cs as u64)
                .read_to_end(&mut out)
        } else {
            flate2::read::DeflateDecoder::new(packed.as_slice())
                .take(cs as u64)
                .read_to_end(&mut out)
        };
        read.map_err(|e| bad(format!("a compressed cluster: {e}")))?;
        if out.len() != cs {
            return Err(bad("a compressed cluster is short"));
        }
        Ok(out)
    }
}
