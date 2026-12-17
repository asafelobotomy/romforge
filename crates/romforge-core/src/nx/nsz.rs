//! NSZ: an NSP whose program and public-data NCAs became NCZs (nsz's
//! rule: the small control, meta and manual NCAs and the tickets stay as
//! they are), in a PFS0 of the same files in the same order. Written stream to
//! stream into a seekable file: the PFS0's header first with its sizes
//! filled in at the end.

use std::collections::HashMap;
use std::io::{self, Read, Seek, SeekFrom, Write};

use sha2::Digest;

use super::crypto::Key;
use super::keys::Keys;
use super::nca::{self, Refused};
use super::ncz;
use super::pfs::{self, Entry, Kind, NewEntry, Partition};

/// nsz pads a PFS0's header to 0x20 bytes.
pub const PFS0_ALIGN: usize = 0x20;

/// Content types nsz compresses: program and public data.
const COMPRESSED_TYPES: [u8; 2] = [0, 5];

/// What happens to one file of the NSP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Copy,
    Compress {
        ticket_key: Option<Key>,
    },
    /// An NCZ back to its NCA (unpacking an NSZ: needs no keys).
    Unpack,
}

/// Unpacking: each NCZ of `part` back to its NCA, the rest copied.
pub fn unpack_steps(part: &Partition) -> Vec<Step> {
    part.entries
        .iter()
        .map(|e| match e.name.ends_with(".ncz") {
            true => Step::Unpack,
            false => Step::Copy,
        })
        .collect()
}

/// Each file's step, or why the game can't be compressed. Every NCA it
/// would compress is checked first, so a game is never written half done.
pub fn plan<R: Read + Seek>(
    f: &mut R,
    part: &Partition,
    base: u64,
    keys: &Keys,
) -> io::Result<Result<Vec<Step>, String>> {
    let mut tickets: HashMap<[u8; 16], Key> = HashMap::new();
    for e in part
        .entries
        .iter()
        .filter(|e| e.name.ends_with(".tik") && e.size <= 0x1000)
    {
        let mut t = vec![0u8; e.size as usize];
        f.seek(SeekFrom::Start(base + e.offset))?;
        f.read_exact(&mut t)?;
        if let Some((rights, key)) = nca::ticket(&t) {
            tickets.insert(rights, key);
        }
    }
    let mut steps = Vec::new();
    for e in &part.entries {
        if !e.name.ends_with(".nca") || e.size < nca::HEADER_LEN as u64 {
            steps.push(Step::Copy);
            continue;
        }
        let mut head = vec![0u8; nca::HEADER_LEN];
        f.seek(SeekFrom::Start(base + e.offset))?;
        f.read_exact(&mut head)?;
        let h = match nca::header(keys, &head) {
            Ok(h) => h,
            Err(r) => return Ok(Err(format!("{}: {r}", e.name))),
        };
        if !COMPRESSED_TYPES.contains(&h.content_type) {
            steps.push(Step::Copy);
            continue;
        }
        let ticket_key = tickets.get(&h.rights_id).copied();
        if let Err(r) = ncz::sections(&h, keys, ticket_key, e.size) {
            return Ok(Err(format!("{}: {r}", e.name)));
        }
        if h.size != e.size {
            return Ok(Err(format!(
                "{}: {}",
                e.name,
                Refused::Unsupported("its header's size isn't the file's".into())
            )));
        }
        steps.push(Step::Compress { ticket_key });
    }
    Ok(Ok(steps))
}

/// A file's new name: `x.nca` becomes `x.ncz` when compressed.
fn new_name(e: &Entry, step: &Step) -> String {
    match step {
        Step::Compress { .. } => format!("{}.ncz", e.name.trim_end_matches(".nca")),
        Step::Unpack => format!("{}.nca", e.name.trim_end_matches(".ncz")),
        Step::Copy => e.name.clone(),
    }
}

/// Each file of the new partition with the SHA-256 of what it must give
/// back: the original file, NCA or not.
pub type Expect = Vec<(String, [u8; 32])>;

/// Write the files of `part` (at `base` in `f`) as a new partition of
/// `kind` into `out`, by `steps`. Returns what each file must read back as,
/// and the new entries (for an XCZ's hashes).
#[allow(clippy::too_many_arguments)]
pub fn write_partition<R: Read + Seek, W: Read + Write + Seek>(
    f: &mut R,
    part: &Partition,
    base: u64,
    kind: Kind,
    align: usize,
    steps: &[Step],
    keys: &Keys,
    threads: usize,
    out: &mut W,
) -> io::Result<(Expect, Vec<NewEntry>)> {
    let start = out.stream_position()?;
    let mut entries: Vec<NewEntry> = part
        .entries
        .iter()
        .zip(steps)
        .map(|(e, s)| NewEntry {
            name: new_name(e, s),
            size: 0,
            hashed: 0,
            sha256: [0; 32],
        })
        .collect();
    let head_len = pfs::header(kind, &entries, align).len() as u64;
    out.write_all(&vec![0u8; head_len as usize])?;
    let mut expect = Vec::new();
    for ((e, step), new) in part.entries.iter().zip(steps).zip(entries.iter_mut()) {
        f.seek(SeekFrom::Start(base + e.offset))?;
        let at = out.stream_position()?;
        let sha = match step {
            Step::Compress { ticket_key } => {
                let w = ncz::write(keys, *ticket_key, (&mut *f).take(e.size), e.size, threads, out)?;
                w.nca_sha256
            }
            Step::Unpack => {
                let mut tee = Tee(sha2::Sha256::new(), &mut *out);
                ncz::restore(f, base + e.offset, e.size, &mut tee)?;
                let sha: [u8; 32] = tee.0.finalize().into();
                // An NCA is named by its content ID: the first half of its
                // SHA-256. A restored NCA must match its name.
                let id: String = sha[..16].iter().map(|b| format!("{b:02x}")).collect();
                if !e.name.to_ascii_lowercase().starts_with(&id) {
                    return Err(io::Error::other(format!("{} doesn't restore to its NCA", e.name)));
                }
                sha
            }
            Step::Copy => {
                let mut sha = sha2::Sha256::new();
                let mut left = e.size;
                let mut buf = vec![0u8; 1 << 20];
                while left > 0 {
                    let n = (left as usize).min(buf.len());
                    f.read_exact(&mut buf[..n])?;
                    sha.update(&buf[..n]);
                    out.write_all(&buf[..n])?;
                    left -= n as u64;
                }
                sha.finalize().into()
            }
        };
        let end = out.stream_position()?;
        new.size = end - at;
        if kind == Kind::Hfs0 {
            // HFS0's hash covers each file's first 0x200 bytes (or all of a
            // shorter one), as the original's usually does.
            new.hashed = e.hashed.min(new.size as u32).max(0x200.min(new.size as u32));
            let mut first = vec![0u8; new.hashed as usize];
            out.seek(SeekFrom::Start(at))?;
            out.read_exact(&mut first)?;
            new.sha256 = sha2::Sha256::digest(&first).into();
            out.seek(SeekFrom::Start(end))?;
        }
        expect.push((new.name.clone(), sha));
    }
    let end = out.stream_position()?;
    out.seek(SeekFrom::Start(start))?;
    out.write_all(&pfs::header(kind, &entries, align))?;
    out.seek(SeekFrom::Start(end))?;
    Ok((expect, entries))
}

/// Compress the NSP `f` into `out` as an NSZ. Returns what each file must
/// read back as; refuses (before writing anything) a game any of whose
/// NCAs can't be compressed with these keys.
pub fn write<R: Read + Seek, W: Read + Write + Seek>(
    f: &mut R,
    keys: &Keys,
    threads: usize,
    out: &mut W,
) -> io::Result<Expect> {
    let part = pfs::read(f, Kind::Pfs0, 0)?.ok_or_else(|| io::Error::other("not an NSP"))?;
    let steps = plan(f, &part, 0, keys)?.map_err(io::Error::other)?;
    if !steps.iter().any(|s| matches!(s, Step::Compress { .. })) {
        return Err(io::Error::other("it has no program NCA to compress"));
    }
    let (expect, _) = write_partition(f, &part, 0, Kind::Pfs0, PFS0_ALIGN, &steps, keys, threads, out)?;
    Ok(expect)
}

/// Unpack the NSZ `f` into `out` as an NSP: each NCZ back to its NCA, no
/// keys needed. Returns what each file must read back as.
pub fn unpack<R: Read + Seek, W: Read + Write + Seek>(f: &mut R, out: &mut W) -> io::Result<Expect> {
    let part = pfs::read(f, Kind::Pfs0, 0)?.ok_or_else(|| io::Error::other("not an NSZ"))?;
    let steps = unpack_steps(&part);
    if !steps.contains(&Step::Unpack) {
        return Err(io::Error::other("it holds no NCZ"));
    }
    let keys = Keys::default();
    let (expect, _) = write_partition(f, &part, 0, Kind::Pfs0, PFS0_ALIGN, &steps, &keys, 1, out)?;
    Ok(expect)
}

/// Read every file of the partition at `base` in `f` back (an NCZ as the
/// NCA it restores to) and compare it with `expect`.
pub fn verify<R: Read + Seek>(
    f: &mut R,
    kind: Kind,
    base: u64,
    expect: &Expect,
) -> io::Result<Result<(), String>> {
    let Some(part) = pfs::read(f, kind, base)? else {
        return Ok(Err("it doesn't read back as a partition".into()));
    };
    if part.entries.len() != expect.len() {
        return Ok(Err("it holds a different number of files".into()));
    }
    for (e, (name, sha)) in part.entries.iter().zip(expect) {
        if &e.name != name {
            return Ok(Err(format!("{name} is missing")));
        }
        let mut h = HashWriter(sha2::Sha256::new());
        if name.ends_with(".ncz") {
            ncz::restore(f, base + e.offset, e.size, &mut h)?;
        } else {
            f.seek(SeekFrom::Start(base + e.offset))?;
            pfs::copy_len(f, &mut h, e.size)?;
        }
        if <[u8; 32]>::from(h.0.finalize()) != *sha {
            return Ok(Err(format!("{name} doesn't read back as the original")));
        }
    }
    Ok(Ok(()))
}

/// Hashes what it passes on.
struct Tee<'a, W: Write>(sha2::Sha256, &'a mut W);

impl<W: Write> Write for Tee<'_, W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.1.write(buf)?;
        self.0.update(&buf[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.1.flush()
    }
}

struct HashWriter(sha2::Sha256);

impl Write for HashWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.update(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::nca::tests::keys;
    use super::super::ncz::tests::nca;
    use super::*;

    /// An NCA's name: its content ID, the first half of its SHA-256.
    pub(crate) fn named(nca: &[u8]) -> String {
        let sha = sha2::Sha256::digest(nca);
        format!(
            "{}.nca",
            sha[..16].iter().map(|b| format!("{b:02x}")).collect::<String>()
        )
    }

    /// A made-up NSP: a program NCA, a ticket and a cnmt.xml.
    pub(crate) fn nsp() -> Vec<u8> {
        let n = nca(0x30_0000, 0x0100_0000_0000_2000);
        let name = named(&n);
        let files: Vec<(&str, Vec<u8>)> = vec![
            (&name, n),
            ("01000000000020000000000000000000.tik", vec![9; 0x2C0]),
            ("x.cnmt.xml", b"<ContentMeta/>".to_vec()),
        ];
        let entries: Vec<NewEntry> = files
            .iter()
            .map(|(name, d)| NewEntry {
                name: (*name).into(),
                size: d.len() as u64,
                hashed: 0,
                sha256: [0; 32],
            })
            .collect();
        let mut out = pfs::header(Kind::Pfs0, &entries, PFS0_ALIGN);
        for (_, d) in files {
            out.extend_from_slice(&d);
        }
        out
    }

    #[test]
    fn an_nsz_holds_the_nsp_s_files_and_reads_back() {
        let src = nsp();
        let mut out = io::Cursor::new(Vec::new());
        let expect = write(&mut io::Cursor::new(&src), &keys(), 2, &mut out).unwrap();
        assert!(expect[0].0.ends_with(".ncz"), "{}", expect[0].0);
        assert_eq!(expect[2].0, "x.cnmt.xml");
        let nsz = out.into_inner();
        assert!(nsz.len() < src.len() / 4, "{}", nsz.len());
        let mut r = io::Cursor::new(&nsz);
        assert_eq!(verify(&mut r, Kind::Pfs0, 0, &expect).unwrap(), Ok(()));
        // The title ID reader sees an NSZ as it sees the NSP.
        let id = crate::ident::read(&nsz).unwrap();
        assert_eq!(id.serial.as_deref(), Some("0100000000002000"));
        // A byte changed in the NCZ's data is caught.
        let mut bad = nsz.clone();
        let last = bad.len() - 0x20;
        bad[last] ^= 1;
        assert!(
            verify(&mut io::Cursor::new(&bad), Kind::Pfs0, 0, &expect)
                .map(|r| r.is_err())
                .unwrap_or(true)
        );
    }

    #[test]
    fn an_nsz_unpacks_to_the_nsp_with_no_keys() {
        let src = nsp();
        let mut nsz = io::Cursor::new(Vec::new());
        write(&mut io::Cursor::new(&src), &keys(), 2, &mut nsz).unwrap();
        let mut out = io::Cursor::new(Vec::new());
        let expect = unpack(&mut io::Cursor::new(nsz.get_ref()), &mut out).unwrap();
        assert!(out.get_ref() == &src, "byte for byte");
        assert_eq!(verify(&mut out, Kind::Pfs0, 0, &expect).unwrap(), Ok(()));
        // An NCZ that doesn't give the NCA its name says is refused.
        let mut bad = nsz.into_inner();
        let mid = bad.len() / 2;
        bad[mid] ^= 1;
        assert!(unpack(&mut io::Cursor::new(bad), &mut io::Cursor::new(Vec::new())).is_err());
    }

    #[test]
    fn a_game_with_a_key_missing_is_left_whole() {
        let mut k = keys();
        k.header = Some([1; 32]);
        let err = write(
            &mut io::Cursor::new(nsp()),
            &k,
            1,
            &mut io::Cursor::new(Vec::new()),
        )
        .unwrap_err();
        assert!(err.to_string().contains("NCA3"), "{err}");
    }
}
