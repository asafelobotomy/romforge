//! The user's Switch key files, recognized by their format only (PLAN.md,
//! milestone 22): `prod.keys` is lines of `name = hex` with the names the
//! emulators read (`header_key`, `key_area_key_application_00`,
//! `titlekek_00`, …); `title.keys` is lines of `<rights ID> = <title key>`,
//! both 32 hex digits. romforge keeps no key values or hashes: a key file
//! is told by its shape, and a key is right only when the data it
//! decrypts passes the format's own check (an NCA header's magic).

use std::collections::HashMap;

use super::crypto::Key;

/// Which key file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyFile {
    Prod,
    Title,
}

impl KeyFile {
    /// Its usual name, which is how emulators look for it.
    pub fn name(self) -> &'static str {
        match self {
            KeyFile::Prod => "prod.keys",
            KeyFile::Title => "title.keys",
        }
    }
}

/// The biggest key file read: a `prod.keys` is a few KiB, a `title.keys`
/// for a large collection some hundred KiB.
pub const MOST: u64 = 4 << 20;

/// The key names whose presence says a file is a `prod.keys`.
const PROD_NAMES: &[&str] = &[
    "header_key",
    "key_area_key_application_",
    "titlekek_",
    "master_key_",
];

/// `(name, hex)` for each `name = hex` line, `None` when any other
/// non-empty line is there (a comment starting `;` or `#` aside).
fn lines(text: &str) -> Option<Vec<(&str, &str)>> {
    let mut out = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        let (name, value) = line.split_once('=')?;
        let (name, value) = (name.trim(), value.trim());
        let named = !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
        if !named || value.is_empty() || value.len() % 2 != 0 || !value.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return None;
        }
        out.push((name, value));
    }
    (!out.is_empty()).then_some(out)
}

fn is_rights_id(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// What a file holding `bytes` is, by its format only.
pub fn recognise(bytes: &[u8]) -> Option<KeyFile> {
    let text = std::str::from_utf8(bytes).ok()?;
    let lines = lines(text)?;
    if lines.iter().all(|(n, v)| is_rights_id(n) && v.len() == 32) {
        return Some(KeyFile::Title);
    }
    let known = |n: &str| PROD_NAMES.iter().any(|k| n.to_ascii_lowercase().starts_with(k));
    lines.iter().any(|(n, _)| known(n)).then_some(KeyFile::Prod)
}

fn bytes<const N: usize>(hex: &str) -> Option<[u8; N]> {
    if hex.len() != N * 2 {
        return None;
    }
    let mut out = [0u8; N];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(hex.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(out)
}

/// The keys an NCA needs, from the user's files, held only in memory.
#[derive(Default, Clone)]
pub struct Keys {
    pub header: Option<[u8; 32]>,
    /// `key_area_key_<application|ocean|system>_<generation>`, by
    /// (kind index 0..3, generation).
    pub key_area: HashMap<(u8, u8), Key>,
    /// `titlekek_<generation>`.
    pub titlekek: HashMap<u8, Key>,
    /// `title.keys`: rights ID to its title key (still encrypted with the
    /// generation's `titlekek`).
    pub titles: HashMap<[u8; 16], Key>,
}

impl std::fmt::Debug for Keys {
    // Never print a key.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Keys")
            .field("header", &self.header.is_some())
            .field("key_area", &self.key_area.len())
            .field("titlekek", &self.titlekek.len())
            .field("titles", &self.titles.len())
            .finish()
    }
}

impl Keys {
    /// Add what a `prod.keys` or `title.keys` holds.
    pub fn add(&mut self, text: &str) {
        let Some(lines) = lines(text) else {
            return;
        };
        for (name, value) in lines {
            let name = name.to_ascii_lowercase();
            if is_rights_id(&name) {
                if let (Some(r), Some(k)) = (bytes::<16>(&name), bytes::<16>(value)) {
                    self.titles.insert(r, k);
                }
                continue;
            }
            let generation = |prefix: &str| {
                name.strip_prefix(prefix)
                    .filter(|g| g.len() == 2)
                    .and_then(|g| u8::from_str_radix(g, 16).ok())
            };
            if name == "header_key" {
                self.header = bytes::<32>(value);
            } else if let Some(g) = generation("titlekek_") {
                bytes::<16>(value).map(|k| self.titlekek.insert(g, k));
            } else {
                for (i, kind) in ["application", "ocean", "system"].iter().enumerate() {
                    if let Some(g) = generation(&format!("key_area_key_{kind}_")) {
                        bytes::<16>(value).map(|k| self.key_area.insert((i as u8, g), k));
                    }
                }
            }
        }
    }

    /// The keys in `dir`'s `prod.keys` and `title.keys`.
    pub fn load(dir: &std::path::Path) -> Keys {
        let mut k = Keys::default();
        for f in [KeyFile::Prod, KeyFile::Title] {
            if let Ok(text) = std::fs::read_to_string(dir.join(f.name())) {
                k.add(&text);
            }
        }
        k
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROD: &str = "header_key = 00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff\n\
        key_area_key_application_00 = 0102030405060708090a0b0c0d0e0f10\n\
        key_area_key_system_0a = 1102030405060708090a0b0c0d0e0f10\n\
        titlekek_01 = 2102030405060708090a0b0c0d0e0f10\n";

    #[test]
    fn key_files_are_told_by_their_shape() {
        assert_eq!(recognise(PROD.as_bytes()), Some(KeyFile::Prod));
        let title = "01007ef00011e0000000000000000000 = 0102030405060708090a0b0c0d0e0f10\n";
        assert_eq!(recognise(title.as_bytes()), Some(KeyFile::Title));
        // Hex lines with names no emulator reads, prose, binary: not keys.
        assert_eq!(recognise(b"foo = 0011\n"), None);
        assert_eq!(recognise(b"header_key is 0011\n"), None);
        assert_eq!(recognise(&[0xff, 0x00, 0x12]), None);
        assert_eq!(recognise(b""), None);
    }

    #[test]
    fn keys_are_read_by_name_and_generation() {
        let mut k = Keys::default();
        k.add(PROD);
        k.add("01007EF00011E0000000000000000000 = 0102030405060708090a0b0c0d0e0f10");
        assert_eq!(k.header.unwrap()[1], 0x11);
        assert_eq!(k.key_area[&(0, 0)][0], 0x01);
        assert_eq!(k.key_area[&(2, 0x0a)][0], 0x11);
        assert_eq!(k.titlekek[&1][0], 0x21);
        assert_eq!(k.titles.len(), 1);
        assert!(!format!("{k:?}").contains("0102"), "never printed");
    }
}
