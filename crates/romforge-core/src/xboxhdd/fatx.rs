//! FATX, the original Xbox's file system, read-only. A partition starts
//! with a 4 KiB superblock (`FATX`, serial, sectors per cluster, the root
//! folder's first cluster), then the FAT (an entry per cluster plus the
//! reserved cluster 0, 16-bit below 0xFFF0 clusters, else 32-bit, rounded
//! up to 4 KiB), then the clusters, numbered from 1. A folder is a chain of
//! clusters of 64-byte entries: name length (0x00 or 0xFF ends the folder,
//! 0xE5 a deleted entry), attributes (0x10 a folder), a 42-byte name, the
//! first cluster, the size, then creation, write and access times (FAT
//! time and date words, years from 2000).

use std::io::Write;
use std::path::{Path, PathBuf};

use super::Disk;
use crate::Error;

mod write;

const SUPERBLOCK: u64 = 0x1000;
const ENTRY: usize = 64;
const DIRECTORY: u8 = 0x10;
/// Folders deeper than this are not walked (a loop in a broken image).
const DEEPEST: usize = 16;

fn bad(why: impl Into<String>) -> Error {
    Error::Launch(format!("not a readable FATX partition: {}", why.into()))
}

fn le32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap_or_default())
}

/// A file or folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub dir: bool,
    pub first: u32,
    pub size: u32,
}

/// An open FATX partition.
#[derive(Debug)]
pub struct Fatx {
    disk: Disk,
    cluster: u64,
    /// FAT entries, the reserved cluster 0 included.
    clusters: u32,
    wide: bool,
    fat_at: u64,
    data_at: u64,
    root: u32,
    /// The highest cluster the data area holds.
    usable: u32,
    /// The FAT, once something is written ([`write`]).
    fat: Option<Vec<u32>>,
}

impl Fatx {
    /// The partition at (offset, size) of `disk`.
    pub fn open(disk: Disk, (start, size): (u64, u64)) -> Result<Self, Error> {
        if start + size > disk.size() {
            return Err(bad("the disk is smaller than the partition"));
        }
        let mut sb = [0u8; 16];
        disk.read_at(start, &mut sb)?;
        if &sb[..4] != b"FATX" {
            return Err(bad("no FATX superblock"));
        }
        let per = le32(&sb, 8);
        if !per.is_power_of_two() || per > 1024 {
            return Err(bad(format!("{per} sectors per cluster")));
        }
        let cluster = u64::from(per) * 512;
        let clusters = u32::try_from(size / cluster + 1).map_err(|_| bad("too many clusters"))?;
        let wide = clusters >= 0xFFF0;
        let fat_len = (u64::from(clusters) * if wide { 4 } else { 2 }).next_multiple_of(SUPERBLOCK);
        let data_at = start + SUPERBLOCK + fat_len;
        let usable = ((start + size).saturating_sub(data_at) / cluster).min(u64::from(clusters - 1)) as u32;
        Ok(Self {
            disk,
            cluster,
            clusters,
            wide,
            fat_at: start + SUPERBLOCK,
            data_at,
            root: le32(&sb, 12),
            usable,
            fat: None,
        })
    }

    /// The cluster after `c` in its chain (`None`: the chain ends).
    fn next(&self, c: u32) -> Result<Option<u32>, Error> {
        let v = if self.wide {
            let mut b = [0u8; 4];
            self.disk.read_at(self.fat_at + u64::from(c) * 4, &mut b)?;
            u32::from_le_bytes(b)
        } else {
            let mut b = [0u8; 2];
            self.disk.read_at(self.fat_at + u64::from(c) * 2, &mut b)?;
            match u16::from_le_bytes(b) {
                v if v >= 0xFFF0 => u32::MAX,
                v => u32::from(v),
            }
        };
        match v {
            v if v >= 0xFFFF_FFF0 => Ok(None),
            v if v == 0 || v >= self.clusters => Err(bad(format!("cluster {c} leads to {v}"))),
            v => Ok(Some(v)),
        }
    }

    /// The clusters of the chain starting at `first`, at most `most`.
    fn chain(&self, first: u32, most: u64) -> Result<Vec<u32>, Error> {
        let mut out = Vec::new();
        let mut at = Some(first);
        while let Some(c) = at {
            if c == 0 || c >= self.clusters {
                return Err(bad(format!("cluster {c}")));
            }
            if out.len() as u64 >= most.min(u64::from(self.clusters)) {
                break;
            }
            out.push(c);
            at = self.next(c)?;
        }
        Ok(out)
    }

    fn read_cluster(&self, c: u32, buf: &mut [u8]) -> Result<(), Error> {
        self.disk
            .read_at(self.data_at + u64::from(c - 1) * self.cluster, buf)
    }

    /// The root folder's first cluster.
    pub fn root_cluster(&self) -> u32 {
        self.root
    }

    /// Make sure everything written is on the disk.
    pub fn sync(&self) -> Result<(), Error> {
        self.disk.sync()
    }

    /// The root folder's entries.
    pub fn root(&self) -> Result<Vec<Entry>, Error> {
        self.read_dir(self.root)
    }

    /// The entries of the folder starting at cluster `first`. Names that
    /// can't be a file name here (`/`, `..`, NUL) are left out.
    pub fn read_dir(&self, first: u32) -> Result<Vec<Entry>, Error> {
        let mut out = Vec::new();
        let mut buf = vec![0u8; self.cluster as usize];
        for c in self.chain(first, u64::MAX)? {
            self.read_cluster(c, &mut buf)?;
            for e in buf.as_chunks::<ENTRY>().0 {
                match e[0] {
                    0x00 | 0xFF => return Ok(out),
                    0xE5 => continue,
                    n if n as usize > 42 => continue,
                    n => {
                        let name: String = e[2..2 + n as usize].iter().map(|&b| char::from(b)).collect();
                        if name == "." || name == ".." || name.contains(['/', '\\', '\0']) {
                            continue;
                        }
                        out.push(Entry {
                            name,
                            dir: e[1] & DIRECTORY != 0,
                            first: le32(e, 44),
                            size: le32(e, 48),
                        });
                    }
                }
            }
        }
        Ok(out)
    }

    /// The entry at `path` (folders by name, any case), from the root.
    pub fn find(&self, path: &Path) -> Result<Option<Entry>, Error> {
        let mut here: Option<Entry> = None;
        for part in path.iter() {
            let entries = match &here {
                None => self.root()?,
                Some(e) if e.dir => self.read_dir(e.first)?,
                Some(_) => return Ok(None),
            };
            let part = part.to_string_lossy();
            match entries.into_iter().find(|e| e.name.eq_ignore_ascii_case(&part)) {
                Some(e) => here = Some(e),
                None => return Ok(None),
            }
        }
        Ok(here)
    }

    /// Every file below the folder `dir`, by its path below it.
    pub fn files(&self, dir: &Entry) -> Result<Vec<(PathBuf, Entry)>, Error> {
        let mut out = Vec::new();
        self.walk(dir, &PathBuf::new(), 0, &mut out)?;
        Ok(out)
    }

    fn walk(
        &self,
        dir: &Entry,
        at: &Path,
        depth: usize,
        out: &mut Vec<(PathBuf, Entry)>,
    ) -> Result<(), Error> {
        if depth >= DEEPEST {
            return Err(bad(format!("{} is nested too deep", at.display())));
        }
        for e in self.read_dir(dir.first)? {
            let rel = at.join(&e.name);
            if e.dir {
                self.walk(&e, &rel, depth + 1, out)?;
            } else {
                out.push((rel, e));
            }
        }
        Ok(())
    }

    /// Write the file `e` into `out`.
    pub fn read_file(&self, e: &Entry, out: &mut impl Write) -> Result<(), Error> {
        let mut left = u64::from(e.size);
        if left == 0 {
            return Ok(());
        }
        let chain = self.chain(e.first, left.div_ceil(self.cluster))?;
        let mut buf = vec![0u8; self.cluster as usize];
        for c in chain {
            self.read_cluster(c, &mut buf)?;
            let n = left.min(self.cluster) as usize;
            out.write_all(&buf[..n])?;
            left -= n as u64;
        }
        if left > 0 {
            return Err(bad(format!("{} is cut short", e.name)));
        }
        Ok(())
    }

    /// The whole file `e`, if it is at most `most` bytes.
    pub fn read_small(&self, e: &Entry, most: u32) -> Result<Option<Vec<u8>>, Error> {
        if e.dir || e.size > most {
            return Ok(None);
        }
        let mut out = Vec::with_capacity(e.size as usize);
        self.read_file(e, &mut out)?;
        Ok(Some(out))
    }
}
