//! AES as an NCA uses it (switchbrew, NCA): ECB for its key area and title
//! keys, XTS with Nintendo's big-endian tweak for its header, CTR for its
//! sections. Only ever with keys the user supplied, and only to write an
//! NSZ/XCZ and read it back (PLAN.md, milestone 23).

use aes::Aes128;
use aes::cipher::{Array, BlockCipherDecrypt, BlockCipherEncrypt, KeyInit};

pub type Key = [u8; 16];

fn cipher(key: &Key) -> Aes128 {
    Aes128::new(key.into())
}

/// One block decrypted with `key` (ECB).
pub fn ecb_decrypt(key: &Key, block: &[u8; 16]) -> [u8; 16] {
    let mut b = Array::from(*block);
    cipher(key).decrypt_block(&mut b);
    b.into()
}

/// One block encrypted with `key` (ECB).
pub fn ecb_encrypt(key: &Key, block: &[u8; 16]) -> [u8; 16] {
    let mut b = Array::from(*block);
    cipher(key).encrypt_block(&mut b);
    b.into()
}

/// The XTS tweak times α in GF(2^128), as IEEE 1619 does it.
fn double(t: &mut [u8; 16]) {
    let mut carry = 0u8;
    for b in t.iter_mut() {
        let next = *b >> 7;
        *b = (*b << 1) | carry;
        carry = next;
    }
    if carry != 0 {
        t[0] ^= 0x87;
    }
}

/// XTS over `data` in `sector`-byte sectors numbered from `first`; the
/// sector number goes into the tweak big-endian (Nintendo's way, not
/// IEEE's). `key` is the header key: data key, then tweak key.
fn xts(key: &[u8; 32], data: &mut [u8], sector: usize, first: u64, decrypt: bool) {
    let (halves, _) = key.as_chunks::<16>();
    let (c1, c2) = (cipher(&halves[0]), cipher(&halves[1]));
    for (i, s) in data.chunks_mut(sector).enumerate() {
        let mut t = Array::from(u128::from(first + i as u64).to_be_bytes());
        c2.encrypt_block(&mut t);
        let mut t: [u8; 16] = t.into();
        for block in s.as_chunks_mut::<16>().0 {
            let mut b = Array::from(*block);
            b.iter_mut().zip(&t).for_each(|(x, y)| *x ^= y);
            if decrypt {
                c1.decrypt_block(&mut b);
            } else {
                c1.encrypt_block(&mut b);
            }
            b.iter_mut().zip(&t).for_each(|(x, y)| *x ^= y);
            block.copy_from_slice(&b);
            double(&mut t);
        }
    }
}

pub fn xts_decrypt(key: &[u8; 32], data: &mut [u8], sector: usize, first: u64) {
    xts(key, data, sector, first, true);
}

pub fn xts_encrypt(key: &[u8; 32], data: &mut [u8], sector: usize, first: u64) {
    xts(key, data, sector, first, false);
}

/// AES-CTR over `data`, which sits at byte `offset` (a multiple of 16) of
/// its section: the counter is the section's upper 8 bytes, then
/// `offset / 16` big-endian (switchbrew, NCA). The same call encrypts and
/// decrypts.
pub fn ctr(key: &Key, upper: &[u8; 8], offset: u64, data: &mut [u8]) {
    debug_assert_eq!(offset % 16, 0);
    let c = cipher(key);
    let mut n = offset / 16;
    for chunk in data.chunks_mut(16 * 64) {
        let mut blocks: Vec<Array<u8, _>> = (0..chunk.len().div_ceil(16))
            .map(|i| {
                let mut b = [0u8; 16];
                b[..8].copy_from_slice(upper);
                b[8..].copy_from_slice(&(n + i as u64).to_be_bytes());
                Array::from(b)
            })
            .collect();
        c.encrypt_blocks(&mut blocks);
        for (d, k) in chunk.iter_mut().zip(blocks.iter().flat_map(|b| b.iter())) {
            *d ^= k;
        }
        n += blocks.len() as u64;
    }
}

/// A made-up key for tests, from a label (never a real key, and no key
/// literal in the code).
#[cfg(test)]
pub(crate) fn made_up<const N: usize>(label: &str) -> [u8; N] {
    use sha2::Digest;
    let mut seed = label.as_bytes().to_vec();
    let mut bytes = Vec::with_capacity(N + 32);
    while bytes.len() < N {
        seed = sha2::Sha256::digest(&seed).to_vec();
        bytes.extend_from_slice(&seed);
    }
    bytes.truncate(N);
    bytes.try_into().unwrap_or_else(|_| unreachable!())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xts_matches_ieee_1619_vector_1_and_round_trips() {
        // IEEE 1619-2007 vector 1: zero keys, sector 0 (the same tweak
        // either byte order), 32 zero bytes.
        let mut d = [0u8; 32];
        xts_encrypt(&[0; 32], &mut d, 0x200, 0);
        assert_eq!(
            crate::hash::hex(&d),
            "917cf69ebd68b2ec9b9fe9a3eadda692cd43d2f59598ed858c02c2652fbf922e"
        );
        let key: [u8; 32] = made_up("xts");
        let plain: Vec<u8> = (0..0x400u32).map(|i| i as u8).collect();
        let mut d = plain.clone();
        xts_encrypt(&key, &mut d, 0x200, 7);
        assert_ne!(d[..0x200], d[0x200..], "each sector its own tweak");
        xts_decrypt(&key, &mut d, 0x200, 7);
        assert_eq!(d, plain);
    }

    #[test]
    fn ctr_runs_on_from_any_block() {
        let key: Key = made_up("ctr");
        let upper = [1, 2, 3, 4, 5, 6, 7, 8];
        let plain: Vec<u8> = (0..0x1000u32).map(|i| (i * 7) as u8).collect();
        let mut whole = plain.clone();
        ctr(&key, &upper, 0x4000, &mut whole);
        let mut tail = plain[0x200..].to_vec();
        ctr(&key, &upper, 0x4200, &mut tail);
        assert_eq!(tail, whole[0x200..]);
        ctr(&key, &upper, 0x4000, &mut whole);
        assert_eq!(whole, plain);
    }

    /// The key and block of FIPS 197, appendix C.1.
    fn fips_197() -> (Key, [u8; 16]) {
        (
            std::array::from_fn(|i| i as u8),
            std::array::from_fn(|i| i as u8 * 0x11),
        )
    }

    #[test]
    fn ecb_matches_fips_197() {
        let (key, plain) = fips_197();
        let sealed = ecb_encrypt(&key, &plain);
        assert_eq!(crate::hash::hex(&sealed), "69c4e0d86a7b0430d8cdb78070b4c55a");
        assert_eq!(ecb_decrypt(&key, &sealed), plain);
    }

    #[test]
    fn ctr_matches_openssl() {
        // openssl enc -aes-128-ctr with the IV 0102030405060708, then block
        // 0x420: 40 zero bytes, so the last block is a partial one.
        let mut d = [0u8; 40];
        ctr(&fips_197().0, &[1, 2, 3, 4, 5, 6, 7, 8], 0x4200, &mut d);
        assert_eq!(
            crate::hash::hex(&d),
            "f19ee9707799a5df373bf44e6f1a68ba642ced630c1ae56c375e8ad828df8e375cfbc0463d873658"
        );
    }

    #[test]
    fn ecb_round_trips() {
        let k: Key = made_up("ecb");
        let b = [5u8; 16];
        assert_eq!(ecb_decrypt(&k, &ecb_encrypt(&k, &b)), b);
    }
}
