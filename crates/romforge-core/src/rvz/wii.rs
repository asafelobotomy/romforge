//! Wii discs in RVZ (milestone 23, part 1): a Wii partition's data is
//! stored decrypted and without its hashes, as Dolphin's
//! `docs/WiaAndRvz.md` describes (`wia_part_t`), and the disc around the
//! partitions as it is. The Wii disc layout is from wiibrew's "Wii disc"
//! page:
//! - the partition tables' info at 0x40000 (four tables: a count and an
//!   offset / 4 each), each entry a partition's offset / 4 and type;
//! - a partition starts with its ticket (the title key encrypted with the
//!   common key at 0x1BF, the title ID at 0x1DC, which common key at
//!   0x1F1), then the data's offset / 4 at 0x2B8 and size / 4 at 0x2BC;
//! - the data is 32 KiB sectors: 0x400 bytes of hashes (AES-128-CBC with
//!   the title key, IV 0), then 0x7C00 bytes of data (the same key, IV the
//!   encrypted hashes' bytes 0x3D0 to 0x3E0).
//!
//! Decryption only to compress (PLAN, milestone 23): the common key comes
//! from the user's own files ([`crate::keys`]); romforge holds no key and
//! no key's hash. A key is right when the partition's first sector passes
//! its own hash check; otherwise nothing is written.

use aes::Aes128;
use aes::cipher::{BlockDecrypt, BlockEncrypt, KeyInit, generic_array::GenericArray};

pub mod hashes;
pub mod layout;
pub mod write;

/// A disc sector, its hashes, and its data.
pub const SECTOR: usize = 0x8000;
pub const HASHES: usize = 0x400;
pub const DATA: usize = SECTOR - HASHES;
/// Sectors whose hashes depend on each other (H2 covers 64): 2 MiB.
pub const BLOCK_SECTORS: usize = 64;
/// The magic at 0x18 of a Wii disc.
pub const MAGIC: [u8; 4] = [0x5D, 0x1C, 0x9E, 0xA3];

/// The common keys a Wii disc's partitions may need, as the user has them.
#[derive(Clone, Default)]
pub struct Keys {
    /// The common key (index 0).
    pub common: Option<[u8; 16]>,
    /// The Korean common key (index 1).
    pub korean: Option<[u8; 16]>,
}

impl std::fmt::Debug for Keys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never a key's value in a log.
        f.debug_struct("Keys")
            .field("common", &self.common.is_some())
            .field("korean", &self.korean.is_some())
            .finish()
    }
}

/// AES-128 with one key.
pub struct Cipher(Aes128);

impl Cipher {
    pub fn new(key: &[u8; 16]) -> Cipher {
        Cipher(Aes128::new(GenericArray::from_slice(key)))
    }

    /// CBC, in place (`data` a whole number of 16-byte blocks), chained
    /// from `iv`; with none, the first block stands alone (the format's
    /// IV of zeros, which a Wii sector's hashes use).
    pub fn decrypt(&self, iv: Option<&[u8; 16]>, data: &mut [u8]) {
        let mut prev = iv.copied();
        for b in data.as_chunks_mut::<16>().0 {
            let cur = *b;
            self.0.decrypt_block(GenericArray::from_mut_slice(b));
            if let Some(p) = prev {
                for (x, p) in b.iter_mut().zip(p) {
                    *x ^= p;
                }
            }
            prev = Some(cur);
        }
    }

    pub fn encrypt(&self, iv: Option<&[u8; 16]>, data: &mut [u8]) {
        let mut prev = iv.copied();
        for b in data.as_chunks_mut::<16>().0 {
            if let Some(p) = prev {
                for (x, p) in b.iter_mut().zip(p) {
                    *x ^= p;
                }
            }
            self.0.encrypt_block(GenericArray::from_mut_slice(b));
            prev = Some(*b);
        }
    }

    /// One encrypted sector as its hashes and data, both decrypted.
    pub fn open_sector(&self, sector: &[u8], hashes: &mut [u8; HASHES], data: &mut [u8]) {
        hashes.copy_from_slice(&sector[..HASHES]);
        let iv: [u8; 16] = sector[0x3D0..0x3E0].try_into().unwrap_or_default();
        self.decrypt(None, hashes);
        data.copy_from_slice(&sector[HASHES..SECTOR]);
        self.decrypt(Some(&iv), data);
    }

    /// The other way: `out` (a sector) from hashes and data.
    pub fn seal_sector(&self, hashes: &[u8; HASHES], data: &[u8], out: &mut [u8]) {
        out[..HASHES].copy_from_slice(hashes);
        self.encrypt(None, &mut out[..HASHES]);
        let iv: [u8; 16] = out[0x3D0..0x3E0].try_into().unwrap_or_default();
        out[HASHES..SECTOR].copy_from_slice(data);
        self.encrypt(Some(&iv), &mut out[HASHES..SECTOR]);
    }
}

/// A partition's title key from its ticket (at least 0x2A4 bytes), with
/// the user's common keys; an error names the key it waits for.
pub fn title_key(ticket: &[u8], keys: &Keys) -> Result<[u8; 16], String> {
    let enc: [u8; 16] = ticket
        .get(0x1BF..0x1CF)
        .and_then(|b| b.try_into().ok())
        .ok_or("a short ticket")?;
    let tid: [u8; 8] = ticket
        .get(0x1DC..0x1E4)
        .and_then(|b| b.try_into().ok())
        .ok_or("a short ticket")?;
    let iv = ticket_iv(tid);
    let common = match ticket.get(0x1F1) {
        Some(0) => keys.common.ok_or("waiting for the Wii common key")?,
        Some(1) => keys.korean.ok_or("waiting for the Wii Korean common key")?,
        _ => return Err("a partition encrypted with a key that isn't a Wii disc's".into()),
    };
    let mut key = enc;
    Cipher::new(&common).decrypt(Some(&iv), &mut key);
    Ok(key)
}

/// A title key's IV: the title ID, then eight zero bytes.
pub fn ticket_iv(title_id: [u8; 8]) -> [u8; 16] {
    (u128::from(u64::from_be_bytes(title_id)) << 64).to_be_bytes()
}

/// A partition offset in its data (hashes not counted) as the offset in
/// its sectors.
pub fn to_raw(offset: u64) -> u64 {
    offset / DATA as u64 * SECTOR as u64 + offset % DATA as u64
}

#[cfg(test)]
pub(crate) mod tests;
