//! The pictures a save carries (milestone 27, stage 3): decoding the
//! consoles' own pixel formats to RGBA, and handing each frame to the page
//! as a PNG data URL.
//!
//! - PlayStation: 4-bit indices into 16 colours of 15-bit BGR (bit 15 is
//!   the semi-transparency flag; 0x0000 is see-through).
//! - GameCube and Wii: RGB5A3 (opaque RGB555 when bit 15 is set, else
//!   ARGB3444) in 4 × 4 tiles, and CI8 (8-bit indices into 256 RGB5A3
//!   colours) in 8 × 4 tiles; both big-endian.

use base64::Engine;

/// One picture, RGBA, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rgba {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Rgba {
    pub(crate) fn new(width: u32, height: u32) -> Self {
        Rgba {
            width,
            height,
            pixels: vec![0; (width * height * 4) as usize],
        }
    }

    pub(crate) fn set(&mut self, x: u32, y: u32, c: [u8; 4]) {
        if x < self.width && y < self.height {
            let i = ((y * self.width + x) * 4) as usize;
            self.pixels[i..i + 4].copy_from_slice(&c);
        }
    }

    /// The picture as a PNG file's bytes.
    pub fn png(&self) -> Option<Vec<u8>> {
        let mut png = Vec::new();
        let enc = image::codecs::png::PngEncoder::new(&mut png);
        image::ImageEncoder::write_image(
            enc,
            &self.pixels,
            self.width,
            self.height,
            image::ExtendedColorType::Rgba8,
        )
        .ok()?;
        Some(png)
    }

    /// The picture as a `data:image/png;base64,…` URL.
    pub fn data_url(&self) -> Option<String> {
        Some(format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(self.png()?)
        ))
    }
}

/// 5 bits to 8.
fn five(v: u16) -> u8 {
    let v = (v & 0x1f) as u8;
    (v << 3) | (v >> 2)
}

/// A PlayStation colour: 15-bit BGR, 0x0000 see-through.
pub fn bgr555(c: u16) -> [u8; 4] {
    if c == 0 {
        return [0; 4];
    }
    [five(c), five(c >> 5), five(c >> 10), 255]
}

/// A GameCube / Wii RGB5A3 colour.
pub fn rgb5a3(c: u16) -> [u8; 4] {
    if c & 0x8000 != 0 {
        [five(c >> 10), five(c >> 5), five(c), 255]
    } else {
        let four = |v: u16| ((v & 0xf) as u8) * 17;
        let a = ((c >> 12) & 7) as u8;
        [
            four(c >> 8),
            four(c >> 4),
            four(c),
            (a << 5) | (a << 2) | (a >> 1),
        ]
    }
}

fn be16(b: &[u8], i: usize) -> u16 {
    u16::from_be_bytes([b[i], b[i + 1]])
}

/// A PlayStation icon frame: 16 × 16, 4 bits a pixel (low nibble first),
/// 128 bytes, with its 16-colour palette.
pub fn ps1_icon(frame: &[u8], palette: &[[u8; 4]; 16]) -> Option<Rgba> {
    let frame = frame.get(..128)?;
    let mut out = Rgba::new(16, 16);
    for (i, b) in frame.iter().enumerate() {
        let (x, y) = ((i % 8) as u32 * 2, (i / 8) as u32);
        out.set(x, y, palette[(b & 0xf) as usize]);
        out.set(x + 1, y, palette[(b >> 4) as usize]);
    }
    Some(out)
}

/// A Dreamcast VMU colour: ARGB4444.
pub fn argb4444(c: u16) -> [u8; 4] {
    let four = |v: u16| ((v & 0xf) as u8) * 17;
    [four(c >> 8), four(c >> 4), four(c), four(c >> 12)]
}

/// A Dreamcast VMU icon frame: 32 × 32, 4 bits a pixel (high nibble
/// first), 512 bytes, with its 16-colour palette.
pub fn vmu_icon(frame: &[u8], palette: &[[u8; 4]; 16]) -> Option<Rgba> {
    let frame = frame.get(..512)?;
    let mut out = Rgba::new(32, 32);
    for (i, b) in frame.iter().enumerate() {
        let (x, y) = ((i % 16) as u32 * 2, (i / 16) as u32);
        out.set(x, y, palette[(b >> 4) as usize]);
        out.set(x + 1, y, palette[(b & 0xf) as usize]);
    }
    Some(out)
}

/// The bytes an RGB5A3 picture of `w` × `h` takes.
pub fn rgb5a3_len(w: u32, h: u32) -> usize {
    (w * h * 2) as usize
}

/// The bytes a CI8 picture of `w` × `h` takes (its palette apart).
pub fn ci8_len(w: u32, h: u32) -> usize {
    (w * h) as usize
}

/// The bytes of a CI8 palette.
pub const PALETTE_LEN: usize = 512;

/// An RGB5A3 picture in 4 × 4 tiles.
pub fn rgb5a3_tiled(data: &[u8], w: u32, h: u32) -> Option<Rgba> {
    let data = data.get(..rgb5a3_len(w, h))?;
    let mut out = Rgba::new(w, h);
    let mut i = 0;
    for ty in (0..h).step_by(4) {
        for tx in (0..w).step_by(4) {
            for y in 0..4 {
                for x in 0..4 {
                    out.set(tx + x, ty + y, rgb5a3(be16(data, i)));
                    i += 2;
                }
            }
        }
    }
    Some(out)
}

/// A CI8 picture in 8 × 4 tiles, with its palette (256 RGB5A3 colours).
pub fn ci8_tiled(data: &[u8], palette: &[u8], w: u32, h: u32) -> Option<Rgba> {
    let data = data.get(..ci8_len(w, h))?;
    let palette = palette.get(..PALETTE_LEN)?;
    let mut out = Rgba::new(w, h);
    let mut i = 0;
    for ty in (0..h).step_by(4) {
        for tx in (0..w).step_by(8) {
            for y in 0..4 {
                for x in 0..8 {
                    let c = be16(palette, data[i] as usize * 2);
                    out.set(tx + x, ty + y, rgb5a3(c));
                    i += 1;
                }
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_decode_as_the_consoles_draw_them() {
        assert_eq!(bgr555(0), [0, 0, 0, 0]);
        assert_eq!(bgr555(0x001f), [255, 0, 0, 255]);
        assert_eq!(bgr555(0x7c00), [0, 0, 255, 255]);
        assert_eq!(rgb5a3(0xfc00), [255, 0, 0, 255]);
        assert_eq!(rgb5a3(0x7fff), [255, 255, 255, 255]);
        assert_eq!(rgb5a3(0x0f00), [255, 0, 0, 0]);
    }

    #[test]
    fn tiles_land_where_they_belong() {
        // 8 × 4 RGB5A3: two tiles; the second tile's first pixel is (4, 0).
        let mut data = vec![0u8; rgb5a3_len(8, 4)];
        data[32] = 0xfc; // tile 2, pixel 0: red
        let p = rgb5a3_tiled(&data, 8, 4).unwrap();
        assert_eq!(&p.pixels[16..20], &[255, 0, 0, 255]);
        assert!(p.data_url().unwrap().starts_with("data:image/png;base64,"));
        // CI8 16 × 4: the second tile's first pixel is (8, 0).
        let mut idx = vec![0u8; ci8_len(16, 4)];
        idx[32] = 1;
        let mut pal = vec![0u8; PALETTE_LEN];
        pal[2] = 0x83; // colour 1: 0x83e0, green
        pal[3] = 0xe0;
        let p = ci8_tiled(&idx, &pal, 16, 4).unwrap();
        assert_eq!(&p.pixels[32..36], &[0, 255, 0, 255]);
    }
}
