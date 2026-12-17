//! XCZ: an XCI whose secure partition's NCAs became NCZs (nsz's
//! `docs/formats.md`: "functionally identical to XCI"). An XCI (switchbrew,
//! XCI) is a card header (`HEAD` at 0x100; a dump with the card's key area
//! first has it at 0x1100) giving the root HFS0's address and length; the
//! root's files are partitions (`update`, `normal`, `secure`, `logo`),
//! each an HFS0. The new file keeps everything before the root as it was,
//! then a new root of the same partitions in the same order: `secure`
//! compressed as an NSZ's files are, the others copied whole. The card
//! header's root length and hash are set to the new root's (its signature
//! no longer fits it; emulators don't check it).

use std::io::{self, Read, Seek, SeekFrom, Write};

use sha2::Digest;

use super::keys::Keys;
use super::nsz::{self, Expect, Step};
use super::pfs::{self, Kind, NewEntry};

/// HFS0 headers on a card are padded to its 0x200-byte pages.
const HFS0_ALIGN: usize = 0x200;

/// Where the card header is (0 or, after a key area, 0x1000), the root
/// HFS0's address and the header length the card gives for it.
pub fn root<R: Read + Seek>(f: &mut R) -> io::Result<Option<(u64, u64, u64)>> {
    for base in [0u64, 0x1000] {
        let mut h = [0u8; 0x200];
        f.seek(SeekFrom::Start(base))?;
        if f.read_exact(&mut h).is_err() {
            return Ok(None);
        }
        if &h[0x100..0x104] == b"HEAD" {
            let le = |r: std::ops::Range<usize>| u64::from_le_bytes(h[r].try_into().unwrap_or_default());
            return Ok(Some((base, base + le(0x130..0x138), le(0x138..0x140))));
        }
    }
    Ok(None)
}

/// What an XCZ must read back as: each partition's name and, for
/// `secure`, its files'; for the others, the SHA-256 of the whole partition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PartExpect {
    Secure(Expect),
    Whole([u8; 32]),
}

fn sha_of<R: Read>(r: &mut R, len: u64) -> io::Result<[u8; 32]> {
    let mut sha = sha2::Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut left = len;
    while left > 0 {
        let n = (left as usize).min(buf.len());
        r.read_exact(&mut buf[..n])?;
        sha.update(&buf[..n]);
        left -= n as u64;
    }
    Ok(sha.finalize().into())
}

/// Compress the XCI `f` into `out` as an XCZ; refuses (before writing)
/// a game whose secure partition can't be compressed with these keys.
pub fn write<R: Read + Seek, W: Read + Write + Seek>(
    f: &mut R,
    keys: &Keys,
    threads: usize,
    out: &mut W,
) -> io::Result<Vec<(String, PartExpect)>> {
    rebuild(f, keys, threads, out, |f, inner, at| {
        let steps = nsz::plan(f, inner, at, keys)?.map_err(io::Error::other)?;
        if !steps.iter().any(|s| matches!(s, Step::Compress { .. })) {
            return Err(io::Error::other("it has no program NCA to compress"));
        }
        Ok(steps)
    })
}

/// Unpack the XCZ `f` into `out` as an XCI: each NCZ of its secure
/// partition back to its NCA, no keys needed.
pub fn unpack<R: Read + Seek, W: Read + Write + Seek>(
    f: &mut R,
    out: &mut W,
) -> io::Result<Vec<(String, PartExpect)>> {
    rebuild(f, &Keys::default(), 1, out, |_, inner, _| {
        let steps = nsz::unpack_steps(inner);
        match steps.contains(&Step::Unpack) {
            true => Ok(steps),
            false => Err(io::Error::other("it holds no NCZ")),
        }
    })
}

/// A new card of `f`'s, its secure partition's files rewritten by the
/// steps `steps` gives for it (`f`, the partition, its address).
fn rebuild<R: Read + Seek, W: Read + Write + Seek>(
    f: &mut R,
    keys: &Keys,
    threads: usize,
    out: &mut W,
    steps: impl FnOnce(&mut R, &pfs::Partition, u64) -> io::Result<Vec<Step>>,
) -> io::Result<Vec<(String, PartExpect)>> {
    let not = || io::Error::other("not an XCI");
    let (card, root_at, _) = root(f)?.ok_or_else(not)?;
    let top = pfs::read(f, Kind::Hfs0, root_at)?.ok_or_else(not)?;
    let secure = top
        .find("secure")
        .ok_or_else(|| io::Error::other("it has no secure partition"))?;
    let secure_at = root_at + secure.offset;
    let inner = pfs::read(f, Kind::Hfs0, secure_at)?.ok_or_else(not)?;
    let steps = steps(f, &inner, secure_at)?;
    // The card header and anything before the root, as they were.
    f.seek(SeekFrom::Start(0))?;
    pfs::copy_len(f, out, root_at)?;
    let mut parts: Vec<NewEntry> = top
        .entries
        .iter()
        .map(|e| NewEntry {
            name: e.name.clone(),
            size: 0,
            hashed: 0,
            sha256: [0; 32],
        })
        .collect();
    let head_len = pfs::header(Kind::Hfs0, &parts, HFS0_ALIGN).len() as u64;
    out.write_all(&vec![0u8; head_len as usize])?;
    let mut expect = Vec::new();
    for (e, new) in top.entries.iter().zip(parts.iter_mut()) {
        let at = out.stream_position()?;
        let made = if e.name == "secure" {
            let (files, entries) = nsz::write_partition(
                f,
                &inner,
                secure_at,
                Kind::Hfs0,
                HFS0_ALIGN,
                &steps,
                keys,
                threads,
                out,
            )?;
            new.hashed = pfs::header(Kind::Hfs0, &entries, HFS0_ALIGN).len() as u32;
            PartExpect::Secure(files)
        } else {
            f.seek(SeekFrom::Start(root_at + e.offset))?;
            let sha = sha_of(&mut (&mut *f).take(e.size), e.size)?;
            f.seek(SeekFrom::Start(root_at + e.offset))?;
            pfs::copy_len(f, out, e.size)?;
            new.hashed = e.hashed.min(e.size as u32);
            PartExpect::Whole(sha)
        };
        let end = out.stream_position()?;
        new.size = end - at;
        out.seek(SeekFrom::Start(at))?;
        new.sha256 = sha_of(out, u64::from(new.hashed))?;
        out.seek(SeekFrom::Start(end))?;
        expect.push((e.name.clone(), made));
    }
    let end = out.stream_position()?;
    let head = pfs::header(Kind::Hfs0, &parts, HFS0_ALIGN);
    out.seek(SeekFrom::Start(root_at))?;
    out.write_all(&head)?;
    // The card header: the root's length and hash, and where the data ends
    // (in 0x200-byte pages, the last one's number).
    out.seek(SeekFrom::Start(card + 0x118))?;
    out.write_all(&(((end - card).div_ceil(0x200) - 1) as u32).to_le_bytes())?;
    out.seek(SeekFrom::Start(card + 0x138))?;
    out.write_all(&(head.len() as u64).to_le_bytes())?;
    out.write_all(&<[u8; 32]>::from(sha2::Sha256::digest(&head)))?;
    out.seek(SeekFrom::Start(end))?;
    Ok(expect)
}

/// Read an XCZ back: every partition as `expect` says.
pub fn verify<R: Read + Seek>(f: &mut R, expect: &[(String, PartExpect)]) -> io::Result<Result<(), String>> {
    let Some((_, root_at, _)) = root(f)? else {
        return Ok(Err("it doesn't read back as an XCI".into()));
    };
    let Some(top) = pfs::read(f, Kind::Hfs0, root_at)? else {
        return Ok(Err("its root partition doesn't read back".into()));
    };
    if top.entries.len() != expect.len() {
        return Ok(Err("it holds a different number of partitions".into()));
    }
    for (e, (name, want)) in top.entries.iter().zip(expect) {
        if &e.name != name {
            return Ok(Err(format!("its {name} partition is missing")));
        }
        match want {
            PartExpect::Secure(files) => {
                if let Err(why) = nsz::verify(f, Kind::Hfs0, root_at + e.offset, files)? {
                    return Ok(Err(why));
                }
            }
            PartExpect::Whole(sha) => {
                f.seek(SeekFrom::Start(root_at + e.offset))?;
                if sha_of(f, e.size)? != *sha {
                    return Ok(Err(format!("its {name} partition doesn't read back as it was")));
                }
            }
        }
    }
    Ok(Ok(()))
}

#[cfg(test)]
mod tests {
    use super::super::nca::tests::keys;
    use super::super::ncz::tests::nca;
    use super::*;

    fn hfs0(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let entries: Vec<NewEntry> = files
            .iter()
            .map(|(n, d)| NewEntry {
                name: (*n).into(),
                size: d.len() as u64,
                hashed: 0x200.min(d.len() as u32),
                sha256: sha2::Sha256::digest(&d[..0x200.min(d.len())]).into(),
            })
            .collect();
        let mut out = pfs::header(Kind::Hfs0, &entries, HFS0_ALIGN);
        for (_, d) in files {
            out.extend_from_slice(d);
        }
        out
    }

    /// A made-up card: header, root at 0xF000 with `update` and `secure`.
    fn xci() -> Vec<u8> {
        let n = nca(0x30_0000, 0x0100_0000_0000_2000);
        let secure = hfs0(&[
            (&super::super::nsz::tests::named(&n), n),
            ("fedcba9876543210fedcba9876543210.cnmt.nca", vec![1; 0x400]),
        ]);
        let update = hfs0(&[("aa.nca", vec![2; 0x600])]);
        let root = hfs0(&[("update", update), ("secure", secure)]);
        let mut out = vec![0u8; 0xF000];
        out[0x100..0x104].copy_from_slice(b"HEAD");
        out[0x130..0x138].copy_from_slice(&0xF000u64.to_le_bytes());
        out[0x138..0x140].copy_from_slice(&0x200u64.to_le_bytes());
        out.extend_from_slice(&root);
        out
    }

    #[test]
    fn an_xcz_keeps_the_card_and_compresses_its_secure_partition() {
        let src = xci();
        let mut out = io::Cursor::new(Vec::new());
        let expect = write(&mut io::Cursor::new(&src), &keys(), 2, &mut out).unwrap();
        let write_expect = expect.clone();
        let xcz = out.into_inner();
        assert!(xcz.len() < src.len() / 2, "{}", xcz.len());
        assert_eq!(xcz[0x100..0x104], *b"HEAD");
        assert_eq!(verify(&mut io::Cursor::new(&xcz), &expect).unwrap(), Ok(()));
        let PartExpect::Secure(files) = &expect[1].1 else {
            panic!("secure second");
        };
        assert!(files[0].0.ends_with(".ncz"), "{}", files[0].0);
        assert_eq!(
            files[1].0, "fedcba9876543210fedcba9876543210.cnmt.nca",
            "meta stays"
        );
        // The root's hash in the card header is the new root's.
        let len = u64::from_le_bytes(xcz[0x138..0x140].try_into().unwrap()) as usize;
        let hash: [u8; 32] = sha2::Sha256::digest(&xcz[0xF000..0xF000 + len]).into();
        assert_eq!(xcz[0x140..0x160], hash);
        // Unpacked, it is an XCI of the same files again, with no keys.
        let mut back = io::Cursor::new(Vec::new());
        let expect = unpack(&mut io::Cursor::new(&xcz), &mut back).unwrap();
        assert_eq!(verify(&mut back, &expect).unwrap(), Ok(()));
        let PartExpect::Secure(files) = &expect[1].1 else {
            panic!("secure second");
        };
        assert!(files.iter().all(|(n, _)| n.ends_with(".nca")), "{files:?}");
        // Its secure partition holds the original NCA again.
        let PartExpect::Secure(first) = &write_expect[1].1 else {
            panic!("secure second");
        };
        assert_eq!(files[0].1, first[0].1);
    }
}
