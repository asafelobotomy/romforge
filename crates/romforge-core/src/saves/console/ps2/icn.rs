//! A PS2 save's 3D icon (`.icn`, named in `icon.sys`), drawn as the
//! Browser shows it before it starts turning: the first shape, from the
//! front, textured. From the format as psdevwiki and mymc's notes give it:
//!
//! - header: `0x010000`, the number of shapes (animation key poses), the
//!   texture type (bit 2: has a texture, bit 3: compressed), 1.0, the
//!   number of vertices (three to a triangle);
//! - each vertex: a position per shape (x, y, z, w as i16, 4096 = 1.0),
//!   a normal, a UV (i16, 4096 = 1.0) and an RGBA colour (128 = 1.0);
//! - the animation: a header (tag 1, frame length, speed, play offset,
//!   frame count), then each frame (shape, key count, 8 bytes, the keys
//!   as pairs of f32);
//! - the texture: 128 × 128 of 15-bit colour (red in the low bits), or,
//!   when compressed, its length then a run code before each run: below
//!   0xff00 the next colour that many times, else 0x10000 − code colours
//!   as they are.
//!
//! The PS2's y points down; an icon stands on y = 0 and rises into
//! negative y, so screen y is y as it is.

use super::super::pixels::Rgba;

const TEX: usize = 128;

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

struct Vertex {
    pos: [f32; 3],
    uv: [f32; 2],
    colour: [u8; 4],
}

/// The texture's 128 × 128 colours, unpacked.
fn texture(b: &[u8], kind: u32) -> Option<Vec<u16>> {
    if kind & 4 == 0 {
        return None;
    }
    if kind & 8 == 0 {
        let raw = b.get(..TEX * TEX * 2)?;
        return Some(raw.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect());
    }
    let len = u32_at(b, 0)? as usize;
    let data = b.get(4..4 + len)?;
    let mut out = Vec::with_capacity(TEX * TEX);
    let mut at = 0;
    while at + 2 <= data.len() && out.len() < TEX * TEX {
        let code = u16_at(data, at)?;
        at += 2;
        if code < 0xff00 {
            let c = u16_at(data, at)?;
            at += 2;
            out.extend(std::iter::repeat_n(c, code as usize));
        } else {
            for _ in 0..0x10000 - code as usize {
                out.push(u16_at(data, at)?);
                at += 2;
            }
        }
    }
    out.resize(TEX * TEX, 0);
    out.truncate(TEX * TEX);
    Some(out)
}

/// The bytes after the animation, where the texture starts.
fn after_animation(b: &[u8], at: usize) -> Option<usize> {
    if u32_at(b, at)? != 1 {
        return Some(at);
    }
    let frames = u32_at(b, at + 16)?;
    let mut at = at + 20;
    for _ in 0..frames.min(4096) {
        let keys = u32_at(b, at + 4)? as usize;
        at += 16 + keys.min(4096) * 8;
    }
    Some(at)
}

fn colour(c: u16) -> [u8; 4] {
    let five = |v: u16| {
        let v = (v & 0x1f) as u8;
        (v << 3) | (v >> 2)
    };
    [five(c), five(c >> 5), five(c >> 10), 255]
}

/// The icon's first pose, `size` pixels square (drawn at twice that and
/// halved, for softer edges).
pub fn render(b: &[u8], size: u32) -> Option<Rgba> {
    if u32_at(b, 0)? != 0x010000 {
        return None;
    }
    let shapes = u32_at(b, 4)? as usize;
    let kind = u32_at(b, 8)?;
    let count = u32_at(b, 16)? as usize;
    if shapes == 0 || count < 3 || count > 100_000 {
        return None;
    }
    let stride = 8 * shapes + 16;
    let start = 20;
    let f = |v: u16| v as i16 as f32 / 4096.0;
    let mut verts = Vec::with_capacity(count);
    for i in 0..count {
        let at = start + i * stride;
        let uv = at + 8 * shapes + 8;
        verts.push(Vertex {
            pos: [f(u16_at(b, at)?), f(u16_at(b, at + 2)?), f(u16_at(b, at + 4)?)],
            uv: [f(u16_at(b, uv)?), f(u16_at(b, uv + 2)?)],
            colour: b.get(uv + 4..uv + 8)?.try_into().ok()?,
        });
    }
    let tex_at = after_animation(b, start + count * stride)?;
    let tex = b.get(tex_at..).and_then(|t| texture(t, kind));

    // Fit the shape's front view into the square, a little inside it.
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for v in &verts {
        for k in 0..2 {
            lo[k] = lo[k].min(v.pos[k]);
            hi[k] = hi[k].max(v.pos[k]);
        }
    }
    let span = (hi[0] - lo[0]).max(hi[1] - lo[1]);
    if !span.is_finite() || span <= 0.0 {
        return None;
    }
    let big = size * 2;
    let scale = big as f32 * 0.92 / span;
    let mid = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    let screen = |v: &Vertex| {
        [
            (v.pos[0] - mid[0]) * scale + big as f32 / 2.0,
            (v.pos[1] - mid[1]) * scale + big as f32 / 2.0,
            v.pos[2],
        ]
    };

    let mut img = Rgba::new(big, big);
    let mut depth = vec![f32::MIN; (big * big) as usize];
    for tri in verts.chunks_exact(3) {
        let p = [screen(&tri[0]), screen(&tri[1]), screen(&tri[2])];
        let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
        if area.abs() < 1e-6 {
            continue;
        }
        let x0 = p.iter().map(|q| q[0]).fold(f32::MAX, f32::min).max(0.0) as u32;
        let x1 = (p.iter().map(|q| q[0]).fold(f32::MIN, f32::max).ceil() as u32).min(big - 1);
        let y0 = p.iter().map(|q| q[1]).fold(f32::MAX, f32::min).max(0.0) as u32;
        let y1 = (p.iter().map(|q| q[1]).fold(f32::MIN, f32::max).ceil() as u32).min(big - 1);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let w = |a: [f32; 3], c: [f32; 3]| (c[0] - a[0]) * (py - a[1]) - (px - a[0]) * (c[1] - a[1]);
                let l = [w(p[1], p[2]) / area, w(p[2], p[0]) / area, w(p[0], p[1]) / area];
                if l.iter().any(|&v| v < 0.0) {
                    continue;
                }
                let z = l[0] * p[0][2] + l[1] * p[1][2] + l[2] * p[2][2];
                let d = &mut depth[(y * big + x) as usize];
                if z < *d {
                    continue;
                }
                *d = z;
                let c = match &tex {
                    Some(t) => {
                        let u = l[0] * tri[0].uv[0] + l[1] * tri[1].uv[0] + l[2] * tri[2].uv[0];
                        let v = l[0] * tri[0].uv[1] + l[1] * tri[1].uv[1] + l[2] * tri[2].uv[1];
                        let tx = (u.rem_euclid(1.0) * TEX as f32) as usize % TEX;
                        let ty = (v.rem_euclid(1.0) * TEX as f32) as usize % TEX;
                        colour(t[ty * TEX + tx])
                    }
                    None => {
                        let c = tri[0].colour;
                        let up = |v: u8| (v as u16 * 2).min(255) as u8;
                        [up(c[0]), up(c[1]), up(c[2]), 255]
                    }
                };
                img.set(x, y, c);
            }
        }
    }
    Some(halve(&img))
}

/// Each 2 × 2 block of pixels averaged into one.
fn halve(img: &Rgba) -> Rgba {
    let (w, h) = (img.width / 2, img.height / 2);
    let mut out = Rgba::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0u32; 4];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let i = (((y * 2 + dy) * img.width + x * 2 + dx) * 4) as usize;
                let a = img.pixels[i + 3] as u32;
                for k in 0..3 {
                    sum[k] += img.pixels[i + k] as u32 * a;
                }
                sum[3] += a;
            }
            let c = if sum[3] == 0 {
                [0; 4]
            } else {
                [
                    (sum[0] / sum[3]) as u8,
                    (sum[1] / sum[3]) as u8,
                    (sum[2] / sum[3]) as u8,
                    (sum[3] / 4) as u8,
                ]
            };
            out.set(x, y, c);
        }
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A one-shape square (two triangles) facing the viewer, textured
    /// with `tex` (compressed: one run of red, then two colours as they
    /// are, the rest left black).
    pub(crate) fn square() -> Vec<u8> {
        let mut b = Vec::new();
        for v in [0x010000u32, 1, 0x0c, 0x3f80_0000, 6] {
            b.extend(v.to_le_bytes());
        }
        let corner = |x: i16, y: i16, u: i16, v: i16| {
            let mut c = Vec::new();
            for n in [x, y, 0, 0, 0, 0, 0, 0, u, v] {
                c.extend(n.to_le_bytes());
            }
            c.extend([128u8, 128, 128, 128]);
            c
        };
        let (n, p) = (-4096i16, 4096i16);
        // The top half of the texture (v below 0.5) is red.
        for (x, y, u, v) in [
            (n, n, 0, 0),
            (p, n, 4095, 0),
            (n, p, 0, 4095),
            (p, n, 4095, 0),
            (p, p, 4095, 4095),
            (n, p, 0, 4095),
        ] {
            b.extend(corner(x, y, u, v));
        }
        for v in [1u32, 0, 0x3f80_0000, 0, 0] {
            b.extend(v.to_le_bytes());
        }
        let mut t = Vec::new();
        for w in [(TEX * TEX / 2) as u16, 0x001f, 0xfffe, 0x03e0, 0x7c00] {
            t.extend(w.to_le_bytes());
        }
        b.extend((t.len() as u32).to_le_bytes());
        b.extend(t);
        b
    }

    #[test]
    fn a_textured_square_fills_the_frame() {
        let img = render(&square(), 32).unwrap();
        assert_eq!((img.width, img.height), (32, 32));
        let at = |x: u32, y: u32| {
            let i = ((y * 32 + x) * 4) as usize;
            img.pixels[i..i + 4].to_vec()
        };
        // Up (negative y) is the top of the picture, and the texture's top.
        assert_eq!(at(16, 4), [255, 0, 0, 255]);
        // Past the run and the two loose colours: black.
        assert_eq!(at(16, 28), [0, 0, 0, 255]);
        // The edge, outside the square: clear.
        assert_eq!(at(0, 0)[3], 0);
    }

    #[test]
    fn the_run_code_reads_runs_and_literals() {
        let mut t = Vec::new();
        for w in [3u16, 7, 0xfffe, 1, 2] {
            t.extend(w.to_le_bytes());
        }
        let mut b = (t.len() as u32).to_le_bytes().to_vec();
        b.extend(t);
        let px = texture(&b, 0x0c).unwrap();
        assert_eq!(&px[..6], &[7, 7, 7, 1, 2, 0]);
        assert!(texture(&b, 0x03).is_none());
    }
}
