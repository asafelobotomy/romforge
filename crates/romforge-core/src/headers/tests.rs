use super::*;

fn kind(prefix: &[u8], size: u64) -> Option<&'static str> {
    detect(prefix, size).map(|h| h.kind)
}

#[test]
fn magic_headers() {
    let mut ines = [0u8; 128];
    ines[..4].copy_from_slice(b"NES\x1a");
    assert_eq!(kind(&ines, 16 + 1024), Some("ines"));

    let mut fds = [0u8; 128];
    fds[..4].copy_from_slice(b"FDS\x1a");
    assert_eq!(kind(&fds, 16 + 1024), Some("fds"));

    let mut lynx = [0u8; 128];
    lynx[..4].copy_from_slice(b"LYNX");
    assert_eq!(kind(&lynx, 64 + 1024), Some("lynx"));

    let mut a78 = [0u8; 128];
    a78[1..10].copy_from_slice(b"ATARI7800");
    assert_eq!(kind(&a78, 128 + 1024), Some("a7800"));
}

#[test]
fn byte_orders() {
    let mut p = [0u8; 128];
    p[..4].copy_from_slice(&N64_V64);
    assert_eq!(kind(&p, 8 * 1024 * 1024), Some("n64-v64"));
    p[..4].copy_from_slice(&N64_N64);
    assert_eq!(kind(&p, 8 * 1024 * 1024), Some("n64-n64"));
    p[..4].copy_from_slice(&[0x80, 0x37, 0x12, 0x40]);
    assert_eq!(kind(&p, 8 * 1024 * 1024), None, "z64 needs nothing");

    let mut smd = [0u8; 128];
    smd[1] = 3;
    smd[8..10].copy_from_slice(&[0xAA, 0xBB]);
    assert_eq!(kind(&smd, 512 + 32 * 1024), Some("smd"));
    // Without the magic the size still strips it as a copier header.
    assert_eq!(kind(&[0u8; 128], 512 + 32 * 1024), Some("snes-copier"));
}

#[test]
fn pc_engine_headers_strip_by_size() {
    assert_eq!(kind(&[0u8; 128], 512 + 256 * 1024), Some("snes-copier"));
}

#[test]
fn lynx_needs_magic() {
    assert_eq!(kind(&[0u8; 128], 64 + 1024), None);
}

#[test]
fn snes_rule_is_size_mod_1024() {
    assert_eq!(kind(&[0u8; 128], 512 + 4096), Some("snes-copier"));
    assert_eq!(kind(&[0u8; 128], 4096), None);
    // The old wrong rule ("rest is a power of two") would miss this.
    assert_eq!(kind(&[0u8; 128], 512 + 3 * 1024), Some("snes-copier"));
    assert_eq!(kind(&[0u8; 128], 512), None);
}

#[test]
fn magic_wins_over_size() {
    let mut ines = [0u8; 128];
    ines[..4].copy_from_slice(b"NES\x1a");
    // 16 + 1520 = 1536, which is also 512 mod 1024.
    assert_eq!(kind(&ines, 1536), Some("ines"));
}

/// A DS header for a chip of 128 KiB << `cap` whose data ends at `used`.
pub(crate) fn nds_header(cap: u8, used: u32) -> Vec<u8> {
    let mut h = vec![0u8; 0x200];
    h[..12].copy_from_slice(b"TRIMMEDGAME\0");
    h[0x0C..0x10].copy_from_slice(b"ATMP");
    h[0x14] = cap;
    h[0x80..0x84].copy_from_slice(&used.to_le_bytes());
    h[0x15C..0x15E].copy_from_slice(&0xCF56u16.to_le_bytes());
    let crc = crc16(&h[..0x15E]);
    h[0x15E..0x160].copy_from_slice(&crc.to_le_bytes());
    h
}

#[test]
fn crc16_is_modbus() {
    // The standard check value of CRC-16/MODBUS.
    assert_eq!(crc16(b"123456789"), 0x4B37);
}

#[test]
fn a_trimmed_ds_card_is_filled_to_its_chip() {
    // A 1 MiB chip (cap 3) with data up to 600 KiB.
    let h = nds_header(3, 600 << 10);
    let rule = detect(&h, 700 << 10).expect("trimmed");
    assert_eq!(rule.kind, "nds-trim");
    assert_eq!(rule.fill(&h, 700 << 10), (1 << 20) - (700 << 10));
    // Whole, cut into its data, or a broken header: no rule.
    assert!(detect(&h, 1 << 20).is_none());
    assert!(detect(&h, 500 << 10).is_none());
    let mut bad = h.clone();
    bad[0x20] ^= 1;
    assert!(detect(&bad, 700 << 10).is_none(), "header CRC must hold");
}

#[test]
fn a_trimmed_ds_card_wins_over_the_snes_size_rule() {
    let h = nds_header(3, 600 << 10);
    assert_eq!(kind(&h, (600 << 10) + 512), Some("nds-trim"));
}

#[test]
fn a_trimmed_3ds_card_is_filled_to_its_image_size() {
    let mut h = vec![0u8; 0x200];
    h[0x100..0x104].copy_from_slice(b"NCSD");
    // A 2 MiB image (0x1000 units), its one partition at 0x10 units,
    // 0x7F0 long: the data ends at 1 MiB.
    h[0x104..0x108].copy_from_slice(&0x1000u32.to_le_bytes());
    h[0x120..0x124].copy_from_slice(&0x10u32.to_le_bytes());
    h[0x124..0x128].copy_from_slice(&0x7F0u32.to_le_bytes());
    let used = 0x800 * 0x200;
    let rule = detect(&h, used).expect("trimmed");
    assert_eq!(rule.kind, "3ds-trim");
    assert_eq!(rule.fill(&h, used), (2 << 20) - used);
    assert!(detect(&h, 2 << 20).is_none(), "whole");
    assert!(detect(&h, used - 1).is_none(), "cut into its data");
}
