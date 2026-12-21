//! Rebuilding a raw CD sector's EDC and ECC (ECMA-130; CD-ROM XA for
//! Mode 2), as a Redump `.bin` holds them.

use crate::disc::SYNC;

pub const SECTOR: usize = 2352;
/// A Mode 2 sector without its sync and header.
pub const MODE2: usize = SECTOR - 16;

/// The EDC's table: CRC-32 with the reversed polynomial 0xD8018001.
const EDC: [u32; 256] = {
    let mut t = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut e = i as u32;
        let mut j = 0;
        while j < 8 {
            e = (e >> 1) ^ if e & 1 != 0 { 0xD801_8001 } else { 0 };
            j += 1;
        }
        t[i] = e;
        i += 1;
    }
    t
};

/// GF(2^8) doubling (polynomial 0x11D), and its inverse helper.
const ECC_F: [u8; 256] = {
    let mut t = [0u8; 256];
    let mut i = 0;
    while i < 256 {
        t[i] = ((i << 1) ^ if i & 0x80 != 0 { 0x11D } else { 0 }) as u8;
        i += 1;
    }
    t
};
const ECC_B: [u8; 256] = {
    let mut t = [0u8; 256];
    let mut i = 0;
    while i < 256 {
        t[i ^ ECC_F[i] as usize] = i as u8;
        i += 1;
    }
    t
};

/// The EDC of `data`, continuing from `edc` (0 to start).
pub fn edc(mut edc: u32, data: &[u8]) -> u32 {
    for &b in data {
        edc = (edc >> 8) ^ EDC[((edc ^ b as u32) & 0xFF) as usize];
    }
    edc
}

/// One of the two Reed-Solomon product codes over `src` (the sector from
/// its header on), written to `dest` (`2 * major` bytes).
fn rspc(src: &[u8], major: usize, minor: usize, mult: usize, inc: usize, dest: &mut [u8]) {
    let size = major * minor;
    for m in 0..major {
        let mut index = (m >> 1) * mult + (m & 1);
        let (mut a, mut b) = (0u8, 0u8);
        for _ in 0..minor {
            let t = src[index];
            index += inc;
            if index >= size {
                index -= size;
            }
            a ^= t;
            b ^= t;
            a = ECC_F[a as usize];
        }
        a = ECC_B[(ECC_F[a as usize] ^ b) as usize];
        dest[m] = a;
        dest[m + major] = a ^ b;
    }
}

/// P then Q parity, over the header and data from 0x0C. Mode 2 computes
/// them as if the header were zeros.
fn ecc(s: &mut [u8; SECTOR], zero_header: bool) {
    let header: [u8; 4] = s[0x0C..0x10].try_into().unwrap_or_default();
    if zero_header {
        s[0x0C..0x10].fill(0);
    }
    let mut p = [0u8; 172];
    rspc(&s[0x0C..0x0C + 2064], 86, 24, 2, 86, &mut p);
    s[0x81C..0x81C + 172].copy_from_slice(&p);
    let mut q = [0u8; 104];
    rspc(&s[0x0C..0x0C + 2236], 52, 43, 86, 88, &mut q);
    s[0x8C8..0x8C8 + 104].copy_from_slice(&q);
    if zero_header {
        s[0x0C..0x10].copy_from_slice(&header);
    }
}

fn put_edc(s: &mut [u8; SECTOR], from: usize, to: usize) {
    let e = edc(0, &s[from..to]);
    s[to..to + 4].copy_from_slice(&e.to_le_bytes());
}

/// A Mode 1 sector from its address (BCD minute, second, frame) and data.
pub fn mode1(address: &[u8], data: &[u8]) -> [u8; SECTOR] {
    let mut s = [0u8; SECTOR];
    s[..12].copy_from_slice(&SYNC);
    s[0x0C..0x0F].copy_from_slice(address);
    s[0x0F] = 1;
    s[0x10..0x810].copy_from_slice(data);
    put_edc(&mut s, 0, 0x810);
    ecc(&mut s, false);
    s
}

/// A Mode 2 Form 1 sector without sync and header, from its subheader
/// (stored once, repeated) and 2048 bytes of data.
pub fn mode2_form1(subheader: &[u8], data: &[u8]) -> [u8; MODE2] {
    let mut s = [0u8; SECTOR];
    s[0x10..0x14].copy_from_slice(subheader);
    s[0x14..0x18].copy_from_slice(subheader);
    s[0x18..0x818].copy_from_slice(data);
    put_edc(&mut s, 0x10, 0x818);
    ecc(&mut s, true);
    s[16..].try_into().unwrap_or([0; MODE2])
}

/// A Mode 2 Form 2 sector without sync and header (2324 bytes of data,
/// an EDC and no ECC).
pub fn mode2_form2(subheader: &[u8], data: &[u8]) -> [u8; MODE2] {
    let mut s = [0u8; SECTOR];
    s[0x10..0x14].copy_from_slice(subheader);
    s[0x14..0x18].copy_from_slice(subheader);
    s[0x18..0x92C].copy_from_slice(data);
    put_edc(&mut s, 0x10, 0x92C);
    s[16..].try_into().unwrap_or([0; MODE2])
}
