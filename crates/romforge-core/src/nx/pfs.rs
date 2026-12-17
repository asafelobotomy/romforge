//! Nintendo Switch's two partition file systems, as switchbrew documents
//! them: PFS0 (an NSP, and the sections inside an NCA) and HFS0 (an XCI's
//! partitions). Both are a header (magic, file count, string table size),
//! a table of entries, the string table, then the files; HFS0's entries
//! also carry a SHA-256 of each file's first `hashed` bytes.

use std::io::{Read, Seek, SeekFrom, Write};

/// Which of the two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Pfs0,
    Hfs0,
}

impl Kind {
    fn magic(self) -> &'static [u8; 4] {
        match self {
            Kind::Pfs0 => b"PFS0",
            Kind::Hfs0 => b"HFS0",
        }
    }

    fn entry_len(self) -> usize {
        match self {
            Kind::Pfs0 => 0x18,
            Kind::Hfs0 => 0x40,
        }
    }
}

/// One file of a partition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    /// From the start of the partition (its header included).
    pub offset: u64,
    pub size: u64,
    /// HFS0: how many of the file's first bytes `sha256` covers.
    pub hashed: u32,
    pub sha256: [u8; 32],
}

/// A partition's files, read from its header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Partition {
    pub kind: Kind,
    /// The header's length: where the files' data starts.
    pub header_len: u64,
    pub entries: Vec<Entry>,
}

/// More files than any real partition holds; a header claiming more is not one.
const MOST_FILES: usize = 0x10000;
/// A string table larger than this is not a real one.
const MOST_NAMES: usize = 1 << 20;

fn le32(b: &[u8]) -> u32 {
    u32::from_le_bytes(b.try_into().unwrap_or_default())
}

fn le64(b: &[u8]) -> u64 {
    u64::from_le_bytes(b.try_into().unwrap_or_default())
}

/// How long `kind`'s header is, from its first 16 bytes, if they are one.
pub fn header_len(kind: Kind, first: &[u8]) -> Option<usize> {
    if first.get(..4)? != kind.magic() {
        return None;
    }
    let files = le32(first.get(4..8)?) as usize;
    let names = le32(first.get(8..12)?) as usize;
    if files > MOST_FILES || names > MOST_NAMES {
        return None;
    }
    Some(0x10 + files * kind.entry_len() + names)
}

/// The partition whose header starts `head` (all of it must be there).
pub fn parse(kind: Kind, head: &[u8]) -> Option<Partition> {
    let len = header_len(kind, head)?;
    let head = head.get(..len)?;
    let files = le32(&head[4..8]) as usize;
    let names_at = 0x10 + files * kind.entry_len();
    let names = &head[names_at..];
    let mut entries = Vec::with_capacity(files);
    for i in 0..files {
        let e = &head[0x10 + i * kind.entry_len()..][..kind.entry_len()];
        let at = le32(&e[0x10..0x14]) as usize;
        let rest = names.get(at..)?;
        let end = rest.iter().position(|&b| b == 0)?;
        let name = std::str::from_utf8(&rest[..end]).ok()?.to_owned();
        // A name is a file in the partition, never a path out of it.
        if name.is_empty() || name.contains(['/', '\\']) || name == ".." {
            return None;
        }
        let rel = le64(&e[0..8]);
        let size = le64(&e[8..16]);
        let offset = (len as u64).checked_add(rel)?;
        offset.checked_add(size)?;
        let (hashed, sha256) = match kind {
            Kind::Pfs0 => (0, [0; 32]),
            Kind::Hfs0 => (le32(&e[0x14..0x18]), e[0x20..0x40].try_into().ok()?),
        };
        entries.push(Entry {
            name,
            offset,
            size,
            hashed,
            sha256,
        });
    }
    Some(Partition {
        kind,
        header_len: len as u64,
        entries,
    })
}

/// The partition at `at` in `f`.
pub fn read<R: Read + Seek>(f: &mut R, kind: Kind, at: u64) -> std::io::Result<Option<Partition>> {
    let mut first = [0u8; 0x10];
    f.seek(SeekFrom::Start(at))?;
    if f.read_exact(&mut first).is_err() {
        return Ok(None);
    }
    let Some(len) = header_len(kind, &first) else {
        return Ok(None);
    };
    let mut head = vec![0u8; len];
    f.seek(SeekFrom::Start(at))?;
    if f.read_exact(&mut head).is_err() {
        return Ok(None);
    }
    Ok(parse(kind, &head))
}

impl Partition {
    pub fn find(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.name == name)
    }
}

/// A file going into a new partition: its name, size and, for HFS0, its
/// hashed length and hash.
#[derive(Debug, Clone)]
pub struct NewEntry {
    pub name: String,
    pub size: u64,
    pub hashed: u32,
    pub sha256: [u8; 32],
}

/// A header for `files` laid out one after another, in order, with its
/// string table padded so the header's length is a multiple of `align`
/// (nsz pads PFS0 to 0x20; HFS0's names go to a 0x200 boundary).
pub fn header(kind: Kind, files: &[NewEntry], align: usize) -> Vec<u8> {
    let mut names = Vec::new();
    let mut at = Vec::with_capacity(files.len());
    for f in files {
        at.push(names.len() as u32);
        names.extend_from_slice(f.name.as_bytes());
        names.push(0);
    }
    let fixed = 0x10 + files.len() * kind.entry_len();
    let total = (fixed + names.len()).div_ceil(align.max(1)) * align.max(1);
    names.resize(total - fixed, 0);
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(kind.magic());
    out.extend_from_slice(&(files.len() as u32).to_le_bytes());
    out.extend_from_slice(&(names.len() as u32).to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    let mut offset = 0u64;
    for (f, name_at) in files.iter().zip(at) {
        out.extend_from_slice(&offset.to_le_bytes());
        out.extend_from_slice(&f.size.to_le_bytes());
        out.extend_from_slice(&name_at.to_le_bytes());
        match kind {
            Kind::Pfs0 => out.extend_from_slice(&[0; 4]),
            Kind::Hfs0 => {
                out.extend_from_slice(&f.hashed.to_le_bytes());
                out.extend_from_slice(&[0; 8]);
                out.extend_from_slice(&f.sha256);
            }
        }
        offset += f.size;
    }
    out.extend_from_slice(&names);
    out
}

/// Copy `len` bytes from `r` to `w`.
pub fn copy_len<R: Read, W: Write + ?Sized>(r: &mut R, w: &mut W, len: u64) -> std::io::Result<()> {
    let n = std::io::copy(&mut r.take(len), w)?;
    if n != len {
        return Err(std::io::Error::new(
            std::io::ErrorKind::UnexpectedEof,
            "the file ends early",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, size: u64) -> NewEntry {
        NewEntry {
            name: name.into(),
            size,
            hashed: 0x200,
            sha256: [7; 32],
        }
    }

    #[test]
    fn a_header_reads_back_as_written() {
        for (kind, align) in [(Kind::Pfs0, 0x20), (Kind::Hfs0, 0x200)] {
            let files = [entry("a.nca", 10), entry("b.tik", 0x2C0)];
            let h = header(kind, &files, align);
            assert_eq!(h.len() % align, 0);
            let p = parse(kind, &h).unwrap();
            assert_eq!(p.header_len, h.len() as u64);
            assert_eq!(p.entries[1].name, "b.tik");
            assert_eq!(p.entries[1].offset, h.len() as u64 + 10);
            assert_eq!(p.entries[1].size, 0x2C0);
            if kind == Kind::Hfs0 {
                assert_eq!((p.entries[0].hashed, p.entries[0].sha256), (0x200, [7; 32]));
            }
        }
    }

    #[test]
    fn names_that_leave_the_partition_or_huge_counts_are_refused() {
        let h = header(Kind::Pfs0, &[entry("../x", 1)], 0x20);
        assert_eq!(parse(Kind::Pfs0, &h), None);
        let mut h = header(Kind::Pfs0, &[entry("x", 1)], 0x20);
        h[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(parse(Kind::Pfs0, &h), None);
        assert_eq!(
            parse(Kind::Hfs0, &header(Kind::Pfs0, &[entry("x", 1)], 0x20)),
            None
        );
    }
}
