//! Wii saves in Dolphin's NAND: `title/<high>/<low>/data/`, its
//! `banner.bin` (plain in the NAND; an exported `data.bin` is encrypted):
//! magic `WIBN`, the title and subtitle in UTF-16, a 192 × 64 banner and
//! 48 × 48 icon frames, all RGB5A3, as Data Management showed them. The
//! game code is the title ID's low half in ASCII (`RSBE`).

use std::path::Path;

use super::pixels::{self, Rgba};
use super::{Card, Entry, Icon, mtime, sorted, text};

const HEADER: usize = 0xa0;

/// A `banner.bin`'s title, subtitle, banner and icon frames (each with
/// how long it shows).
pub type Banner = (String, String, Option<Rgba>, Vec<(Rgba, u32)>);

/// A `banner.bin`, if the bytes are one.
pub fn banner(b: &[u8]) -> Option<Banner> {
    if !b.starts_with(b"WIBN") || b.len() < HEADER {
        return None;
    }
    let title = text::utf16_be(&b[0x20..0x60]);
    let subtitle = text::utf16_be(&b[0x60..0xa0]);
    let banner = b.get(HEADER..).and_then(|d| pixels::rgb5a3_tiled(d, 192, 64));
    let speeds = u16::from_be_bytes([b[8], b[9]]);
    let mut at = HEADER + pixels::rgb5a3_len(192, 64);
    let mut icon = Vec::new();
    for i in 0..8 {
        let speed = u32::from((speeds >> (2 * i)) & 3);
        let Some(img) = b.get(at..).and_then(|d| pixels::rgb5a3_tiled(d, 48, 48)) else {
            break;
        };
        // A still icon has speed 0 for its only frame.
        if speed == 0 && i > 0 {
            break;
        }
        icon.push((img, speed.max(1) * 4 * 1000 / 60));
        at += pixels::rgb5a3_len(48, 48);
    }
    Some((title, subtitle, banner, icon))
}

/// The game code a title ID's low half spells, if it is letters and digits.
pub fn game_code(low: &str) -> Option<String> {
    let n = u32::from_str_radix(low, 16).ok()?;
    let s: String = n.to_be_bytes().iter().map(|&c| c as char).collect();
    s.chars().all(|c| c.is_ascii_alphanumeric()).then_some(s)
}

/// The saves in a NAND root (`title/00010000/<low>/data/`), as one card.
pub fn card(nand: &Path, note: Option<String>) -> Card {
    let mut entries = Vec::new();
    for high in ["00010000", "00010004"] {
        for e in sorted(&nand.join("title").join(high)) {
            let low = e.file_name().to_string_lossy().into_owned();
            let data = e.path().join("data");
            let Ok(b) = std::fs::read(data.join("banner.bin")) else {
                continue;
            };
            let Some((title, subtitle, banner, icon)) = banner(&b) else {
                continue;
            };
            let (mut size, mut modified) = (0, 0);
            for f in walkdir::WalkDir::new(&data).into_iter().filter_map(Result::ok) {
                if f.file_type().is_file() {
                    size += f.metadata().map_or(0, |m| m.len());
                    modified = modified.max(mtime(f.path()));
                }
            }
            entries.push(Entry {
                id: format!("{high}/{low}"),
                serial: game_code(&low),
                title,
                subtitle,
                size,
                modified,
                banner: banner.as_ref().and_then(Rgba::data_url),
                icon: Icon {
                    ms: icon.iter().map(|(_, ms)| *ms).collect(),
                    frames: icon.iter().filter_map(|(i, _)| i.data_url()).collect(),
                },
                path: data,
                ..Entry::default()
            });
        }
    }
    Card {
        name: "Wii System Memory".into(),
        path: nand.to_path_buf(),
        editable: false,
        note,
        entries,
        ..Card::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_banner_gives_its_titles_and_pictures() {
        let mut b = vec![0u8; HEADER + pixels::rgb5a3_len(192, 64) + 2 * pixels::rgb5a3_len(48, 48)];
        b[..4].copy_from_slice(b"WIBN");
        b[8..10].copy_from_slice(&0b0101u16.to_be_bytes());
        for (i, c) in "Wii Sports".encode_utf16().enumerate() {
            b[0x20 + i * 2..0x22 + i * 2].copy_from_slice(&c.to_be_bytes());
        }
        let (title, sub, banner, icon) = super::banner(&b).unwrap();
        assert_eq!((title.as_str(), sub.as_str()), ("Wii Sports", ""));
        assert_eq!(banner.unwrap().width, 192);
        assert_eq!(icon.len(), 2);
        assert_eq!(game_code("52535045").as_deref(), Some("RSPE"));
        assert_eq!(game_code("00000001"), None);

        let nand = tempfile::tempdir().unwrap();
        let data = nand.path().join("title/00010000/52535045/data");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join("banner.bin"), &b).unwrap();
        let c = card(nand.path(), None);
        assert_eq!(c.entries.len(), 1);
        assert_eq!(c.entries[0].serial.as_deref(), Some("RSPE"));
        assert_eq!(c.entries[0].id, "00010000/52535045");
    }
}
