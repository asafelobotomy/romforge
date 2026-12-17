//! NCZ, nsz's compressed NCA (nsz `docs/formats.md`, MIT): the NCA's first
//! 0x4000 bytes as they are (its header, still encrypted), a section
//! table (`NCZSECTN`: offset, size, crypto type, key, counter for each),
//! then the rest of the NCA *decrypted*, compressed with zstd. romforge
//! writes nsz's block form (`NCZBLOCK`: independent zstd blocks and their
//! sizes), which a reader can seek in, as emulators need.
//!
//! Reading one back encrypts each section again with its stored key and
//! counter, which gives the NCA's bytes exactly; the writer checks that
//! by SHA-256 before anything else happens to the original.

use std::io::{self, Read, Seek, SeekFrom, Write};

use sha2::Digest;

use super::crypto::{self, Key};
use super::keys::Keys;
use super::nca::{self, Crypto, Header, Refused};

/// The plain part of an NCZ: the NCA's header area.
pub const PLAIN: u64 = 0x4000;
const SECTIONS_MAGIC: &[u8; 8] = b"NCZSECTN";
const BLOCK_MAGIC: &[u8; 8] = b"NCZBLOCK";
/// nsz's default block size, 2^20 bytes.
pub const BLOCK_EXPONENT: u8 = 20;
/// A middle zstd level: nsz's default (18) takes hours for a large game.
pub const LEVEL: i32 = 9;

/// One entry of the section table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NczSection {
    pub offset: u64,
    pub size: u64,
    pub crypto: u8,
    pub key: Key,
    pub counter: [u8; 16],
}

impl NczSection {
    fn bytes(&self) -> [u8; 0x40] {
        let mut b = [0u8; 0x40];
        b[0..8].copy_from_slice(&self.offset.to_le_bytes());
        b[8..16].copy_from_slice(&self.size.to_le_bytes());
        b[16..24].copy_from_slice(&u64::from(self.crypto).to_le_bytes());
        b[32..48].copy_from_slice(&self.key);
        b[48..64].copy_from_slice(&self.counter);
        b
    }

    fn parse(b: &[u8]) -> Option<NczSection> {
        let le = |r: std::ops::Range<usize>| u64::from_le_bytes(b[r].try_into().unwrap_or_default());
        Some(NczSection {
            offset: le(0..8),
            size: le(8..16),
            crypto: u8::try_from(le(16..24)).ok()?,
            key: b.get(32..48)?.try_into().ok()?,
            counter: b.get(48..64)?.try_into().ok()?,
        })
    }

    fn upper(&self) -> [u8; 8] {
        self.counter[..8].try_into().unwrap_or_default()
    }
}

/// The section table for an NCA of `size` bytes whose header is `h`:
/// its sections from 0x4000 to the end, the gaps between them as plain
/// sections, so every byte is covered once.
pub fn sections(
    h: &Header,
    keys: &Keys,
    ticket_key: Option<Key>,
    size: u64,
) -> Result<Vec<NczSection>, Refused> {
    let mut out = Vec::new();
    let mut at = PLAIN;
    let plain = |offset: u64, size: u64| NczSection {
        offset,
        size,
        crypto: Crypto::None.number(),
        key: [0; 16],
        counter: [0; 16],
    };
    let mut key = None;
    for s in &h.sections {
        let end = s.offset.checked_add(s.size).filter(|&e| e <= size);
        let Some(end) = end.filter(|_| s.offset >= at) else {
            return Err(Refused::Unsupported(
                "its sections overlap or run past its end".into(),
            ));
        };
        if s.offset > at {
            out.push(plain(at, s.offset - at));
        }
        match s.crypto {
            Crypto::None => out.push(plain(s.offset, s.size)),
            Crypto::Ctr => {
                if key.is_none() {
                    key = Some(h.ctr_key(keys, ticket_key)?);
                }
                let mut counter = [0u8; 16];
                counter[..8].copy_from_slice(&s.ctr_upper);
                out.push(NczSection {
                    offset: s.offset,
                    size: s.size,
                    crypto: Crypto::Ctr.number(),
                    key: key.unwrap_or_default(),
                    counter,
                });
            }
            Crypto::CtrEx => {
                return Err(Refused::Unsupported(
                    "it is an update's patch (BKTR), which romforge doesn't compress yet".into(),
                ));
            }
            Crypto::Xts | Crypto::Other(_) => {
                return Err(Refused::Unsupported(format!(
                    "a section uses encryption type {}, which NCZ doesn't hold",
                    s.crypto.number()
                )));
            }
        }
        at = end;
    }
    if size > at {
        out.push(plain(at, size - at));
    }
    Ok(out)
}

/// Run each CTR section's keystream over `data`, which starts at NCA
/// offset `at`: decrypts, and encrypts again.
pub fn crypt(sections: &[NczSection], at: u64, data: &mut [u8]) {
    let end = at + data.len() as u64;
    for s in sections.iter().filter(|s| s.crypto == Crypto::Ctr.number()) {
        let (from, to) = (s.offset.max(at), (s.offset + s.size).min(end));
        if from >= to {
            continue;
        }
        // The keystream runs from a 16-byte boundary.
        let aligned = from & !0xF;
        let lead = (from - aligned) as usize;
        let piece = &mut data[(from - at) as usize..(to - at) as usize];
        if lead == 0 {
            crypto::ctr(&s.key, &s.upper(), from, piece);
        } else {
            let mut tmp = vec![0u8; lead + piece.len()];
            tmp[lead..].copy_from_slice(piece);
            crypto::ctr(&s.key, &s.upper(), aligned, &mut tmp);
            piece.copy_from_slice(&tmp[lead..]);
        }
    }
}

/// Whether an NCA can be compressed with these keys, from its first
/// [`nca::HEADER_LEN`] bytes.
pub fn check(keys: &Keys, head: &[u8], ticket_key: Option<Key>) -> Result<Header, Refused> {
    let h = nca::header(keys, head)?;
    sections(&h, keys, ticket_key, h.size)?;
    Ok(h)
}

/// What writing an NCZ found: the NCA's SHA-256 and the NCZ's length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Written {
    pub nca_sha256: [u8; 32],
    pub len: u64,
}

fn refused(r: Refused) -> io::Error {
    io::Error::other(r.to_string())
}

/// Compress the NCA `src` (exactly `size` bytes) into `out` as an NCZ,
/// on `threads` threads.
pub fn write(
    keys: &Keys,
    ticket_key: Option<Key>,
    mut src: impl Read,
    size: u64,
    threads: usize,
    out: &mut (impl Write + Seek),
) -> io::Result<Written> {
    let start = out.stream_position()?;
    let mut head = vec![0u8; PLAIN as usize];
    src.read_exact(&mut head)?;
    let h = nca::header(keys, &head).map_err(refused)?;
    if h.size != size {
        return Err(refused(Refused::Unsupported(format!(
            "its header gives {} bytes, the file has {size}",
            h.size
        ))));
    }
    let table = sections(&h, keys, ticket_key, size).map_err(refused)?;
    let mut sha = sha2::Sha256::new();
    sha.update(&head);
    out.write_all(&head)?;
    out.write_all(SECTIONS_MAGIC)?;
    out.write_all(&(table.len() as u64).to_le_bytes())?;
    for s in &table {
        out.write_all(&s.bytes())?;
    }
    let block = 1usize << BLOCK_EXPONENT;
    let body = size - PLAIN;
    let blocks = body.div_ceil(block as u64);
    let sizes_at = out.stream_position()? + 24;
    out.write_all(BLOCK_MAGIC)?;
    out.write_all(&[2, 1, 0, BLOCK_EXPONENT])?;
    out.write_all(&(blocks as u32).to_le_bytes())?;
    out.write_all(&body.to_le_bytes())?;
    out.write_all(&vec![0u8; blocks as usize * 4])?;
    let mut lens = Vec::with_capacity(blocks as usize);
    let mut read = 0u64;
    let mut hashing = HashingReader {
        r: &mut src,
        sha: &mut sha,
    };
    crate::chunks::in_order(
        &mut hashing,
        block,
        threads,
        |i, chunk| {
            let mut plain = chunk.to_vec();
            crypt(&table, PLAIN + i * block as u64, &mut plain);
            let z = crate::chunks::zstd(&plain, LEVEL)?;
            // A block that doesn't shrink is stored as it is (nsz's rule).
            Ok(if z.len() < plain.len() { z } else { plain })
        },
        |data, n| {
            out.write_all(&data)?;
            lens.push(data.len() as u32);
            read += n as u64;
            Ok(())
        },
    )?;
    if read != body {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "the NCA ends early"));
    }
    let end = out.stream_position()?;
    out.seek(SeekFrom::Start(sizes_at))?;
    for l in &lens {
        out.write_all(&l.to_le_bytes())?;
    }
    out.seek(SeekFrom::Start(end))?;
    Ok(Written {
        nca_sha256: sha.finalize().into(),
        len: end - start,
    })
}

struct HashingReader<'a, R> {
    r: &'a mut R,
    sha: &'a mut sha2::Sha256,
}

impl<R: Read> Read for HashingReader<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.r.read(buf)?;
        self.sha.update(&buf[..n]);
        Ok(n)
    }
}

/// The NCA an NCZ at `at` in `f` (of `len` bytes) holds, written to `out`
/// as it was; solid and block NCZs alike.
pub fn restore<R: Read + Seek>(f: &mut R, at: u64, len: u64, out: &mut impl Write) -> io::Result<u64> {
    let bad = |what: &str| io::Error::new(io::ErrorKind::InvalidData, format!("NCZ: {what}"));
    f.seek(SeekFrom::Start(at))?;
    let mut head = vec![0u8; PLAIN as usize];
    f.read_exact(&mut head)?;
    out.write_all(&head)?;
    let mut magic = [0u8; 16];
    f.read_exact(&mut magic)?;
    if &magic[..8] != SECTIONS_MAGIC {
        return Err(bad("no section table"));
    }
    let count = u64::from_le_bytes(magic[8..].try_into().unwrap_or_default());
    if count > 0x1000 {
        return Err(bad("too many sections"));
    }
    let mut table = Vec::new();
    for _ in 0..count {
        let mut b = [0u8; 0x40];
        f.read_exact(&mut b)?;
        table.push(NczSection::parse(&b).ok_or_else(|| bad("a bad section"))?);
    }
    let body_at = f.stream_position()?;
    let mut peek = [0u8; 24];
    f.read_exact(&mut peek)?;
    let mut written = PLAIN;
    let mut put = |data: &mut Vec<u8>, written: &mut u64| -> io::Result<()> {
        crypt(&table, *written, data);
        out.write_all(data)?;
        *written += data.len() as u64;
        Ok(())
    };
    if &peek[..8] == BLOCK_MAGIC {
        let exponent = peek[11];
        if !(14..=32).contains(&exponent) {
            return Err(bad("a bad block size"));
        }
        let block = 1u64 << exponent;
        let blocks = u32::from_le_bytes(peek[12..16].try_into().unwrap_or_default()) as u64;
        let body = u64::from_le_bytes(peek[16..24].try_into().unwrap_or_default());
        if blocks != body.div_ceil(block) {
            return Err(bad("its block count doesn't fit its size"));
        }
        let mut sizes = vec![0u8; blocks as usize * 4];
        f.read_exact(&mut sizes)?;
        for (i, s) in sizes.as_chunks::<4>().0.iter().enumerate() {
            let stored = u32::from_le_bytes(*s) as usize;
            let plain = block.min(body - i as u64 * block) as usize;
            let mut data = vec![0u8; stored];
            f.read_exact(&mut data)?;
            let mut data = if stored < plain {
                zstd::bulk::decompress(&data, plain)?
            } else {
                data
            };
            if data.len() != plain {
                return Err(bad("a block of the wrong size"));
            }
            put(&mut data, &mut written)?;
        }
    } else {
        f.seek(SeekFrom::Start(body_at))?;
        let rest = (at + len).saturating_sub(body_at);
        let mut dec = zstd::stream::read::Decoder::new(f.take(rest))?;
        let mut buf = vec![0u8; 1 << 20];
        loop {
            let n = crate::chunks::read_full(&mut dec, &mut buf)?;
            if n == 0 {
                break;
            }
            let mut data = buf[..n].to_vec();
            put(&mut data, &mut written)?;
        }
    }
    Ok(written)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::nca::tests::{keys, plain_header};
    use super::*;

    /// A made-up NCA: the test header, then `len` bytes of one CTR
    /// section, encrypted.
    pub(crate) fn nca(len: u64, title: u64) -> Vec<u8> {
        let k = keys();
        let key: Key = crypto::made_up("content");
        let plain = plain_header(len, &key, title);
        let mut out = nca::encrypt_header(&k, &plain).unwrap();
        out.resize(PLAIN as usize, 0);
        let mut body: Vec<u8> = (0..len).map(|i| (i / 1000) as u8).collect();
        crypto::ctr(&key, &[1, 2, 3, 4, 5, 6, 7, 8], PLAIN, &mut body);
        out.extend_from_slice(&body);
        out
    }

    #[test]
    fn an_ncz_restores_to_its_nca_byte_for_byte() {
        let k = keys();
        let len = 3 * (1 << BLOCK_EXPONENT) + 0x1200;
        let n = nca(len, 0x0100_0000_0000_2000);
        let mut out = io::Cursor::new(Vec::new());
        let w = write(&k, None, &n[..], n.len() as u64, 2, &mut out).unwrap();
        assert_eq!(w.nca_sha256, <[u8; 32]>::from(sha2::Sha256::digest(&n)));
        let ncz = out.into_inner();
        assert!(ncz.len() < n.len() / 4, "decrypted, it compresses: {}", ncz.len());
        let mut back = Vec::new();
        restore(&mut io::Cursor::new(&ncz), 0, ncz.len() as u64, &mut back).unwrap();
        assert!(back == n, "the same bytes");
    }

    #[test]
    fn without_the_keys_an_nca_is_refused() {
        let n = nca(0x400, 1);
        let mut none = keys();
        none.key_area.clear();
        let err = write(
            &none,
            None,
            &n[..],
            n.len() as u64,
            1,
            &mut io::Cursor::new(Vec::new()),
        )
        .unwrap_err();
        assert!(err.to_string().contains("key_area_key_application_00"), "{err}");
        assert!(check(&keys(), &n, None).is_ok());
    }
}
