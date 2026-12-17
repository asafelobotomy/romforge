//! Writing to a FATX partition, for putting a save folder back: a folder
//! from the host is written whole into free clusters ([`Fatx::write_tree`]),
//! read back by the caller, then linked into its parent in one 64-byte
//! write ([`Fatx::link`]), and only then is the folder it replaced freed
//! ([`Fatx::free_tree`]). A crash before the link leaves clusters marked
//! used and unreferenced (lost space), never a folder half old and half new.
//!
//! New entries get the same time in all three of their time fields (the
//! kernel's order and `pyfatx`'s disagree, so either reads it right).

use std::path::Path;

use super::{DIRECTORY, ENTRY, Entry, Fatx, bad, le32};
use crate::Error;

/// A free cluster in the FAT.
const FREE: u32 = 0;
/// The longest name a FATX entry holds.
const NAME_MOST: usize = 42;
const DELETED: u8 = 0xE5;
/// Folders deeper than this are not written.
const DEEPEST: usize = 16;

impl Fatx {
    /// The FAT, read whole the first time (32-bit values; a 16-bit end of
    /// chain as 0xFFFF).
    fn fat(&mut self) -> Result<&mut Vec<u32>, Error> {
        if self.fat.is_none() {
            let width = if self.wide { 4 } else { 2 };
            let mut raw = vec![0u8; self.clusters as usize * width];
            self.disk.read_at(self.fat_at, &mut raw)?;
            let v = if self.wide {
                raw.as_chunks::<4>()
                    .0
                    .iter()
                    .map(|c| u32::from_le_bytes(*c))
                    .collect()
            } else {
                raw.as_chunks::<2>()
                    .0
                    .iter()
                    .map(|c| u32::from(u16::from_le_bytes(*c)))
                    .collect()
            };
            self.fat = Some(v);
        }
        Ok(self.fat.as_mut().unwrap_or_else(|| unreachable!()))
    }

    fn end_of_chain(&self) -> u32 {
        if self.wide { u32::MAX } else { 0xFFFF }
    }

    /// Set the FAT entry of cluster `c` to `v`, in memory and on the disk.
    fn set_fat(&mut self, c: u32, v: u32) -> Result<(), Error> {
        self.fat()?[c as usize] = v;
        let at = self.fat_at + u64::from(c) * if self.wide { 4 } else { 2 };
        if self.wide {
            self.disk.write_at(at, &v.to_le_bytes())
        } else {
            self.disk.write_at(at, &(v as u16).to_le_bytes())
        }
    }

    /// `n` free clusters, chained.
    fn alloc(&mut self, n: usize) -> Result<Vec<u32>, Error> {
        let usable = self.usable;
        let fat = self.fat()?;
        let got: Vec<u32> = (2..=usable)
            .filter(|&c| fat[c as usize] == FREE)
            .take(n)
            .collect();
        if got.len() < n {
            return Err(bad("the partition is full"));
        }
        let end = self.end_of_chain();
        for (i, &c) in got.iter().enumerate() {
            self.set_fat(c, got.get(i + 1).copied().unwrap_or(end))?;
        }
        Ok(got)
    }

    /// Write `data` into new clusters; its first cluster (0 when empty).
    /// Each cluster is padded with `fill`.
    fn put(&mut self, data: &[u8], fill: u8) -> Result<u32, Error> {
        if data.is_empty() {
            return Ok(0);
        }
        let cs = self.cluster as usize;
        let chain = self.alloc(data.len().div_ceil(cs))?;
        for (c, part) in chain.iter().zip(data.chunks(cs)) {
            let mut buf = part.to_vec();
            buf.resize(cs, fill);
            self.disk
                .write_at(self.data_at + u64::from(c - 1) * self.cluster, &buf)?;
        }
        Ok(chain[0])
    }

    /// Write the host folder `from` into free clusters, not yet linked
    /// anywhere: its entry, named `name`.
    pub fn write_tree(&mut self, from: &Path, name: &str) -> Result<Entry, Error> {
        let first = self.write_dir(from, 0)?;
        Ok(Entry {
            name: checked(name)?.to_owned(),
            dir: true,
            first,
            size: 0,
        })
    }

    fn write_dir(&mut self, from: &Path, depth: usize) -> Result<u32, Error> {
        if depth >= DEEPEST {
            return Err(bad(format!("{} is nested too deep", from.display())));
        }
        let mut kids: Vec<_> = std::fs::read_dir(from)?.collect::<Result<_, _>>()?;
        kids.sort_by_key(|e| e.file_name());
        let mut entries = Vec::new();
        for k in kids {
            let name = k.file_name().to_string_lossy().into_owned();
            let kind = k.file_type()?;
            let e = if kind.is_dir() {
                let first = self.write_dir(&k.path(), depth + 1)?;
                Entry {
                    name,
                    dir: true,
                    first,
                    size: 0,
                }
            } else if kind.is_file() {
                let data = std::fs::read(k.path())?;
                let size = u32::try_from(data.len()).map_err(|_| bad(format!("{name} is over 4 GiB")))?;
                Entry {
                    name,
                    dir: false,
                    first: self.put(&data, 0)?,
                    size,
                }
            } else {
                return Err(bad(format!("{} is not a file or a folder", k.path().display())));
            };
            entries.extend(dirent(&e)?);
        }
        // A folder always has a cluster; unused entries read 0xFF.
        if entries.is_empty() {
            entries.push(0xFF);
        }
        self.put(&entries, 0xFF)
    }

    /// Put `new` into the folder starting at cluster `parent`, over the
    /// entry of the same name if there is one; with `None`, take the entry
    /// named `name` out. Returns the entry replaced or taken out.
    pub fn link(&mut self, parent: u32, name: &str, new: Option<&Entry>) -> Result<Option<Entry>, Error> {
        let cs = self.cluster as usize;
        let chain = self.chain(parent, u64::MAX)?;
        let (mut old, mut free) = (None, None);
        let mut buf = vec![0u8; cs];
        'clusters: for &c in &chain {
            self.read_cluster(c, &mut buf)?;
            for (i, e) in buf.as_chunks::<ENTRY>().0.iter().enumerate() {
                let at = self.data_at + u64::from(c - 1) * self.cluster + (i * ENTRY) as u64;
                match e[0] {
                    0x00 | 0xFF => {
                        free.get_or_insert((at, true));
                        break 'clusters;
                    }
                    DELETED => {
                        free.get_or_insert((at, false));
                    }
                    n if (n as usize) <= NAME_MOST => {
                        let here = String::from_utf8_lossy(&e[2..2 + n as usize]).into_owned();
                        if here.eq_ignore_ascii_case(name) {
                            let first = le32(e, 44);
                            old = Some((
                                at,
                                Entry {
                                    name: here,
                                    dir: e[1] & DIRECTORY != 0,
                                    first,
                                    size: le32(e, 48),
                                },
                            ));
                            break 'clusters;
                        }
                    }
                    _ => {}
                }
            }
        }
        let bytes = new.map(dirent).transpose()?;
        match (&old, bytes) {
            (Some((at, _)), Some(b)) => self.disk.write_at(*at, &b)?,
            (Some((at, _)), None) => self.disk.write_at(*at, &[DELETED])?,
            (None, None) => {}
            (None, Some(b)) => {
                let at = match free {
                    Some((at, ends)) => {
                        // The slot after it must still end the folder.
                        let next = at + ENTRY as u64;
                        if ends && !(next - self.data_at).is_multiple_of(self.cluster) {
                            self.disk.write_at(next, &[0xFF])?;
                        }
                        at
                    }
                    None => {
                        let last = *chain.last().unwrap_or(&parent);
                        let c = self.alloc(1)?[0];
                        self.disk
                            .write_at(self.data_at + u64::from(c - 1) * self.cluster, &vec![0xFF; cs])?;
                        self.disk.sync()?;
                        self.set_fat(last, c)?;
                        self.data_at + u64::from(c - 1) * self.cluster
                    }
                };
                self.disk.sync()?;
                self.disk.write_at(at, &b)?;
            }
        }
        self.disk.sync()?;
        Ok(old.map(|(_, e)| e))
    }

    /// Free the clusters of `e` and, for a folder, of everything in it.
    pub fn free_tree(&mut self, e: &Entry) -> Result<(), Error> {
        if e.dir {
            for (_, f) in self.files(e)? {
                self.free_chain(f.first)?;
            }
            let mut dirs = vec![e.clone()];
            while let Some(d) = dirs.pop() {
                dirs.extend(self.read_dir(d.first)?.into_iter().filter(|k| k.dir));
                self.free_chain(d.first)?;
            }
        } else {
            self.free_chain(e.first)?;
        }
        self.disk.sync()
    }

    fn free_chain(&mut self, first: u32) -> Result<(), Error> {
        if first == 0 {
            return Ok(());
        }
        for c in self.chain(first, u64::MAX)? {
            self.set_fat(c, FREE)?;
        }
        Ok(())
    }
}

/// `name` if a FATX entry can hold it.
fn checked(name: &str) -> Result<&str, Error> {
    let ok = !name.is_empty()
        && name.len() <= NAME_MOST
        && name != "."
        && name != ".."
        && name.bytes().all(|b| b.is_ascii_graphic() || b == b' ')
        && !name.contains(['/', '\\']);
    if ok {
        Ok(name)
    } else {
        Err(bad(format!("{name:?} can't be a FATX name")))
    }
}

/// The 64-byte entry of `e`, its times now.
fn dirent(e: &Entry) -> Result<[u8; ENTRY], Error> {
    let name = checked(&e.name)?;
    let mut out = [0xFFu8; ENTRY];
    out[0] = name.len() as u8;
    out[1] = if e.dir { DIRECTORY } else { 0 };
    out[2..2 + name.len()].copy_from_slice(name.as_bytes());
    out[44..48].copy_from_slice(&e.first.to_le_bytes());
    out[48..52].copy_from_slice(&e.size.to_le_bytes());
    let (time, date) = fat_now();
    for at in [52, 56, 60] {
        out[at..at + 2].copy_from_slice(&time.to_le_bytes());
        out[at + 2..at + 4].copy_from_slice(&date.to_le_bytes());
    }
    Ok(out)
}

/// Now as FAT (time, date) words, years from 2000, UTC.
fn fat_now() -> (u16, u16) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let (days, rest) = (secs / 86_400, secs % 86_400);
    // Howard Hinnant's days-to-civil.
    let z = days as i64 + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = (yoe + era * 400 + i64::from(m <= 2) - 2000).clamp(0, 127);
    let time = ((rest / 3600) << 11) | ((rest / 60 % 60) << 5) | ((rest % 60) / 2);
    ((time as u16), (y << 9 | m << 5 | d) as u16)
}
