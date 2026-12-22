//! DuckStation keeps the connect token encrypted in `settings.ini`
//! (`[Cheevos] Token`), as its `achievements.cpp` (2026-10) writes it:
//! AES-128-CBC, zero-padded to the block, then base64. The key and IV are
//! the two halves of SHA-256 over the machine's id (`/etc/machine-id` as
//! read, newline included) and the user name, hashed again 100 times. A
//! token it can't decrypt makes it ask for the password again.

use aes::Aes128;
use aes::cipher::{BlockCipherEncrypt, KeyInit};
use base64::Engine;
use sha2::{Digest as _, Sha256};

/// Where DuckStation reads the machine's id on Linux.
pub const MACHINE_ID: &str = "/etc/machine-id";

/// The key: SHA-256 over the machine id and the user name, then over
/// itself 100 times.
fn key(machine: &[u8], user: &str) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(machine);
    h.update(user.as_bytes());
    let mut key: [u8; 32] = h.finalize().into();
    for _ in 0..100 {
        key = Sha256::digest(key).into();
    }
    key
}

/// `token` as DuckStation keeps it for `user` on the machine whose id is
/// `machine`.
pub fn duckstation(token: &str, user: &str, machine: &[u8]) -> String {
    let k = key(machine, user);
    let (halves, _) = k.as_chunks::<16>();
    let cipher = Aes128::new((&halves[0]).into());
    let mut data = token.as_bytes().to_vec();
    data.resize(data.len().div_ceil(16) * 16, 0);
    let mut prev = halves[1];
    for block in data.as_chunks_mut::<16>().0 {
        for (b, p) in block.iter_mut().zip(prev) {
            *b ^= p;
        }
        cipher.encrypt_block(block.into());
        prev = *block;
    }
    base64::engine::general_purpose::STANDARD.encode(data)
}

/// This machine's id as DuckStation reads it; empty when there is none
/// (then it keys on the user name alone).
pub fn machine_id() -> Vec<u8> {
    std::fs::read(MACHINE_ID).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use aes::cipher::BlockCipherDecrypt;

    use super::*;

    /// Decrypting gives the token back (CBC with the key's second half
    /// as IV), and the padding is zeros, as DuckStation strips them.
    #[test]
    fn round_trip() {
        let machine = b"0123456789abcdef0123456789abcdef\n";
        let enc = duckstation("AbCdEfGh12345678", "Player", machine);
        // The same key and token through Python's hashlib and openssl.
        assert_eq!(enc, "cP3jDobBu2LjbSk2qhvKew==");
        assert_eq!(
            duckstation("AbCdEfGh12345678xyz", "Player", machine),
            "cP3jDobBu2LjbSk2qhvKe5mU3tQN5Aj7qaMyz3sLPi8=",
            "a second block chains from the first, padded with zeros"
        );
        let raw = base64::engine::general_purpose::STANDARD.decode(&enc).unwrap();
        assert_eq!(raw.len(), 16, "one block, no padding block added");
        let k = key(machine, "Player");
        let cipher = Aes128::new(k[..16].try_into().unwrap());
        let mut block: [u8; 16] = raw.try_into().unwrap();
        cipher.decrypt_block((&mut block).into());
        for (b, p) in block.iter_mut().zip(&k[16..]) {
            *b ^= p;
        }
        assert_eq!(&block, b"AbCdEfGh12345678");

        let short = duckstation("tok", "Player", machine);
        let raw = base64::engine::general_purpose::STANDARD.decode(short).unwrap();
        assert_eq!(raw.len(), 16);
        assert_ne!(
            duckstation("tok", "Other", machine),
            duckstation("tok", "Player", machine)
        );
    }
}
