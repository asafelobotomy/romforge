//! The text a save carries: PlayStation titles in Shift-JIS (mostly its
//! full-width letters, shown here as plain ones), GameCube comments in
//! Shift-JIS or Windows-1252 by the game's region, Wii titles in UTF-16.

/// Up to the first NUL.
fn until_nul(b: &[u8]) -> &[u8] {
    &b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]
}

/// Full-width ASCII (U+FF01 to U+FF5E) and the ideographic space as plain
/// ASCII; runs of spaces as one; trimmed.
fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let c = match c {
            '\u{3000}' => ' ',
            '\u{ff01}'..='\u{ff5e}' => char::from_u32(c as u32 - 0xfee0).unwrap_or(c),
            c if c.is_control() => ' ',
            c => c,
        };
        if c == ' ' && out.ends_with(' ') {
            continue;
        }
        out.push(c);
    }
    out.trim().to_owned()
}

/// Shift-JIS text up to its first NUL.
pub fn shift_jis(b: &[u8]) -> String {
    let (s, _, _) = encoding_rs::SHIFT_JIS.decode(until_nul(b));
    fold(&s)
}

/// Windows-1252 text up to its first NUL.
pub fn latin(b: &[u8]) -> String {
    let (s, _, _) = encoding_rs::WINDOWS_1252.decode(until_nul(b));
    fold(&s)
}

/// UTF-16 big-endian text up to its first NUL.
pub fn utf16_be(b: &[u8]) -> String {
    let units: Vec<u16> = b
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&c| u16::from_be_bytes(c))
        .take_while(|&u| u != 0)
        .collect();
    fold(&String::from_utf16_lossy(&units))
}

/// UTF-8 text up to its first NUL (PARAM.SFO).
pub fn utf8(b: &[u8]) -> String {
    fold(&String::from_utf8_lossy(until_nul(b)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_width_titles_read_as_plain_text() {
        // "ＦＦ７　ＳＡＶＥ" in Shift-JIS, then padding.
        let b = b"\x82\x65\x82\x65\x82\x56\x81\x40\x82\x72\x82\x60\x82\x75\x82\x64\0\0\0";
        assert_eq!(shift_jis(b), "FF7 SAVE");
        // Kana stay kana.
        assert_eq!(shift_jis(b"\x83\x51\x81\x5b\x83\x80"), "ゲーム");
        assert_eq!(latin(b"Caf\xe9\0junk"), "Café");
        assert_eq!(utf16_be(b"\0W\0i\0i\0\0\0x"), "Wii");
    }
}
