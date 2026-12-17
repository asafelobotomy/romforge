//! An NCA's header (switchbrew, NCA), decrypted with the user's
//! `header_key` only to compress it (milestone 23). A key is right when
//! the header it decrypts says `NCA3`; anything else (a wrong key, an
//! older NCA2/NCA0 layout) is reported and the game left alone.

use super::crypto::{self, Key};
use super::keys::Keys;

/// The encrypted header's length: the header and its four section headers.
pub const HEADER_LEN: usize = 0xC00;
/// The NCA's sections are counted in 0x200-byte media units.
pub const MEDIA_UNIT: u64 = 0x200;

/// How a section is encrypted (its section header's byte 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Crypto {
    None,
    Xts,
    Ctr,
    /// CTR with the counter's upper half changing by region (BKTR, an
    /// update's patch section).
    CtrEx,
    Other(u8),
}

impl Crypto {
    fn from(b: u8) -> Crypto {
        match b {
            1 => Crypto::None,
            2 => Crypto::Xts,
            3 => Crypto::Ctr,
            4 => Crypto::CtrEx,
            b => Crypto::Other(b),
        }
    }

    /// The number nsz stores for it (its `cryptoType`).
    pub fn number(self) -> u8 {
        match self {
            Crypto::None => 1,
            Crypto::Xts => 2,
            Crypto::Ctr => 3,
            Crypto::CtrEx => 4,
            Crypto::Other(b) => b,
        }
    }
}

/// One section: where it is in the NCA and how to decrypt it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub offset: u64,
    pub size: u64,
    pub crypto: Crypto,
    /// The CTR's upper 8 bytes, from its section header (stored
    /// little-endian at 0x140, used big-endian).
    pub ctr_upper: [u8; 8],
}

/// What the decrypted header says.
#[derive(Clone)]
pub struct Header {
    pub plain: Vec<u8>,
    pub size: u64,
    pub title_id: u64,
    pub content_type: u8,
    pub rights_id: [u8; 16],
    /// The master key generation the NCA's keys come from (0-based).
    pub generation: u8,
    pub key_area_kind: u8,
    pub sections: Vec<Section>,
}

impl std::fmt::Debug for Header {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Header")
            .field("size", &self.size)
            .field("title_id", &format_args!("{:016X}", self.title_id))
            .field("sections", &self.sections)
            .finish_non_exhaustive()
    }
}

/// Why an NCA can't be compressed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    NoHeaderKey,
    /// The header doesn't decrypt to `NCA3`: a wrong key or another layout.
    NotNca3,
    /// A key the user's files don't have, by its name in `prod.keys` or,
    /// for a title key, the rights ID `title.keys` would need.
    MissingKey(String),
    /// A section romforge doesn't compress yet, and why.
    Unsupported(String),
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refused::NoHeaderKey => write!(f, "prod.keys has no header_key"),
            Refused::NotNca3 => write!(
                f,
                "its header doesn't decrypt to NCA3 with your header_key (a wrong key, or an older NCA)"
            ),
            Refused::MissingKey(k) => write!(f, "it needs {k}, which your key files don't have"),
            Refused::Unsupported(why) => f.write_str(why),
        }
    }
}

fn le32(b: &[u8]) -> u32 {
    u32::from_le_bytes(b.try_into().unwrap_or_default())
}

fn le64(b: &[u8]) -> u64 {
    u64::from_le_bytes(b.try_into().unwrap_or_default())
}

/// Decrypt and read the first [`HEADER_LEN`] bytes of an NCA.
pub fn header(keys: &Keys, enc: &[u8]) -> Result<Header, Refused> {
    let key = keys.header.ok_or(Refused::NoHeaderKey)?;
    let mut plain = enc.get(..HEADER_LEN).ok_or(Refused::NotNca3)?.to_vec();
    crypto::xts_decrypt(&key, &mut plain, 0x200, 0);
    if &plain[0x200..0x204] != b"NCA3" {
        return Err(Refused::NotNca3);
    }
    let generation = plain[0x206].max(plain[0x220]).saturating_sub(1);
    let mut sections = Vec::new();
    for i in 0..4 {
        let e = &plain[0x240 + i * 0x10..][..0x10];
        let (start, end) = (u64::from(le32(&e[0..4])), u64::from(le32(&e[4..8])));
        if end <= start {
            continue;
        }
        let fs = &plain[0x400 + i * 0x200..][..0x200];
        let mut upper = [0u8; 8];
        for (j, b) in upper.iter_mut().enumerate() {
            *b = fs[0x140 + 7 - j];
        }
        sections.push(Section {
            offset: start * MEDIA_UNIT,
            size: (end - start) * MEDIA_UNIT,
            crypto: Crypto::from(fs[4]),
            ctr_upper: upper,
        });
    }
    sections.sort_by_key(|s| s.offset);
    Ok(Header {
        size: le64(&plain[0x208..0x210]),
        title_id: le64(&plain[0x210..0x218]),
        content_type: plain[0x205],
        rights_id: plain[0x230..0x240].try_into().unwrap_or_default(),
        generation,
        key_area_kind: plain[0x207],
        sections,
        plain,
    })
}

/// The bytes of `h`, encrypted again: what an NCZ keeps of the NCA.
pub fn encrypt_header(keys: &Keys, plain: &[u8]) -> Option<Vec<u8>> {
    let mut enc = plain.get(..HEADER_LEN)?.to_vec();
    crypto::xts_encrypt(&keys.header?, &mut enc, 0x200, 0);
    Some(enc)
}

impl Header {
    pub fn has_rights_id(&self) -> bool {
        self.rights_id != [0; 16]
    }

    /// The key a CTR section is decrypted with: the title key for a game
    /// sold with a ticket (`ticket_key` from its ticket, else
    /// `title.keys`), else the key area's third key.
    pub fn ctr_key(&self, keys: &Keys, ticket_key: Option<Key>) -> Result<Key, Refused> {
        let g = self.generation;
        if self.has_rights_id() {
            let enc = ticket_key
                .or_else(|| keys.titles.get(&self.rights_id).copied())
                .ok_or_else(|| {
                    Refused::MissingKey(format!("the title key of {}", crate::hash::hex(&self.rights_id)))
                })?;
            let kek = keys
                .titlekek
                .get(&g)
                .ok_or_else(|| Refused::MissingKey(format!("titlekek_{g:02x}")))?;
            return Ok(crypto::ecb_decrypt(kek, &enc));
        }
        let kind = self.key_area_kind;
        let kek = keys.key_area.get(&(kind, g)).ok_or_else(|| {
            let name = ["application", "ocean", "system"]
                .get(kind as usize)
                .unwrap_or(&"application");
            Refused::MissingKey(format!("key_area_key_{name}_{g:02x}"))
        })?;
        let enc: [u8; 16] = self.plain[0x300 + 0x20..0x300 + 0x30]
            .try_into()
            .unwrap_or_default();
        Ok(crypto::ecb_decrypt(kek, &enc))
    }
}

/// A ticket's rights ID and (still encrypted) title key, if it is a
/// common ticket (switchbrew, Ticket): a personalized one's key is
/// encrypted for one console and is never used.
pub fn ticket(t: &[u8]) -> Option<([u8; 16], Key)> {
    let sig = match le32(t.get(..4)?) {
        0x10000 | 0x10003 => 0x200 + 0x3C,
        0x10001 | 0x10004 => 0x100 + 0x3C,
        0x10002 | 0x10005 => 0x3C + 0x40,
        _ => return None,
    };
    let d = t.get(4 + sig..)?;
    if *d.get(0x141)? != 0 {
        return None;
    }
    Some((
        d.get(0x160..0x170)?.try_into().ok()?,
        d.get(0x40..0x50)?.try_into().ok()?,
    ))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Keys made up for tests, and an NCA header that uses them.
    pub(crate) fn keys() -> Keys {
        let mut k = Keys::default();
        k.add(
            "header_key = 101112131415161718191a1b1c1d1e1f202122232425262728292a2b2c2d2e2f\n\
             key_area_key_application_00 = 3132333435363738393a3b3c3d3e3f40\n\
             titlekek_00 = 5152535455565758595a5b5c5d5e5f60\n",
        );
        k
    }

    /// A plain header for one CTR section at 0x4000 of `len` bytes, its
    /// key area's third key `ctr_key` (encrypted with the test kek).
    pub(crate) fn plain_header(len: u64, ctr_key: &Key, title: u64) -> Vec<u8> {
        let mut h = vec![0u8; HEADER_LEN];
        h[0x200..0x204].copy_from_slice(b"NCA3");
        h[0x205] = 0; // program
        h[0x208..0x210].copy_from_slice(&(0x4000 + len).to_le_bytes());
        h[0x210..0x218].copy_from_slice(&title.to_le_bytes());
        h[0x240..0x244].copy_from_slice(&(0x4000u32 / 0x200).to_le_bytes());
        h[0x244..0x248].copy_from_slice(&((0x4000 + len as u32) / 0x200).to_le_bytes());
        let kek = keys().key_area[&(0, 0)];
        h[0x320..0x330].copy_from_slice(&crypto::ecb_encrypt(&kek, ctr_key));
        h[0x400 + 4] = 3;
        h[0x400 + 0x140..0x400 + 0x148].copy_from_slice(&0x0102_0304_0506_0708u64.to_le_bytes());
        h
    }

    #[test]
    fn a_header_decrypts_with_the_right_key_only() {
        let k = keys();
        let ctr: Key = crypto::made_up("content");
        let plain = plain_header(0x400, &ctr, 0x0100_0000_0000_1000);
        let enc = encrypt_header(&k, &plain).unwrap();
        let h = header(&k, &enc).unwrap();
        assert_eq!(h.title_id, 0x0100_0000_0000_1000);
        assert_eq!(
            h.sections,
            [Section {
                offset: 0x4000,
                size: 0x400,
                crypto: Crypto::Ctr,
                ctr_upper: [1, 2, 3, 4, 5, 6, 7, 8],
            }]
        );
        assert_eq!(h.ctr_key(&k, None).unwrap(), ctr);
        let mut wrong = k.clone();
        wrong.header = Some([0; 32]);
        assert_eq!(header(&wrong, &enc).unwrap_err(), Refused::NotNca3);
        let mut none = k.clone();
        none.key_area.clear();
        assert_eq!(
            h.ctr_key(&none, None).unwrap_err(),
            Refused::MissingKey("key_area_key_application_00".into())
        );
    }

    #[test]
    fn a_common_ticket_gives_its_rights_id_and_key() {
        let mut t = vec![0u8; 4 + 0x13C + 0x180];
        t[..4].copy_from_slice(&0x10004u32.to_le_bytes());
        let d = 4 + 0x13C;
        t[d + 0x40..d + 0x50].fill(0xAA);
        t[d + 0x160..d + 0x170].fill(0xBB);
        assert_eq!(ticket(&t), Some(([0xBB; 16], [0xAA; 16])));
        t[d + 0x141] = 1;
        assert_eq!(ticket(&t), None, "personalized");
    }
}
