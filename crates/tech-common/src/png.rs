//! 16×16 RGBA PNG encoder (uncompressed DEFLATE). No image crate.

/// Solid 16×16 PNG, RGB `color`, full alpha, darkened border.
#[must_use]
pub fn solid_16(color: [u8; 3]) -> Vec<u8> {
    chest_16(color, false)
}

/// Chest-style 16×16: fill, dark frame, latch.
#[must_use]
pub fn chest_16(color: [u8; 3], crystal: bool) -> Vec<u8> {
    let mut rgba = vec![0u8; 16 * 16 * 4];
    for y in 0..16 {
        for x in 0..16 {
            let i = (y * 16 + x) * 4;
            let border = x == 0 || y == 0 || x == 15 || y == 15;
            let latch = (x == 7 || x == 8) && (y == 7 || y == 8 || y == 9);
            let [mut r, mut g, mut b] = color;
            let mut a = if crystal { 180 } else { 255 };
            if border {
                r /= 2;
                g /= 2;
                b /= 2;
                a = 255;
            } else if latch {
                r = r.saturating_add(40);
                g = g.saturating_add(40);
                b = b.saturating_add(20);
            } else if y == 6 {
                r = r.saturating_sub(20);
                g = g.saturating_sub(20);
                b = b.saturating_sub(20);
            }
            rgba[i] = r;
            rgba[i + 1] = g;
            rgba[i + 2] = b;
            rgba[i + 3] = a;
        }
    }
    encode(16, 16, &rgba)
}

/// Item 16×16: fill with a plus-shaped glyph.
#[must_use]
pub fn item_16(color: [u8; 3]) -> Vec<u8> {
    let mut rgba = vec![0u8; 16 * 16 * 4];
    for y in 0..16 {
        for x in 0..16 {
            let i = (y * 16 + x) * 4;
            let border = x == 0 || y == 0 || x == 15 || y == 15;
            let glyph = (6..=9).contains(&x) || (6..=9).contains(&y);
            let [mut r, mut g, mut b] = color;
            if border {
                r /= 3;
                g /= 3;
                b /= 3;
            } else if glyph {
                r = r.saturating_add(50);
                g = g.saturating_add(50);
            } else {
                r = r.saturating_sub(30);
                g = g.saturating_sub(30);
                b = b.saturating_sub(30);
            }
            rgba[i] = r;
            rgba[i + 1] = g;
            rgba[i + 2] = b;
            rgba[i + 3] = 255;
        }
    }
    encode(16, 16, &rgba)
}

/// Pipe body 16×16: opaque fill, dark rim, inner lip, lit left/top.
///
/// Original PumpkinSlop art. Mapped onto 6-wide cable elements with UV 0..16
/// so the rim reads on the small faces. Pipez textures are ARR; this is not a copy.
#[must_use]
pub fn pipe_16(color: [u8; 3]) -> Vec<u8> {
    encode(16, 16, &pipe_rgba(color))
}

fn pipe_rgba(color: [u8; 3]) -> [u8; 16 * 16 * 4] {
    let mut rgba = [0u8; 16 * 16 * 4];
    for y in 0..16 {
        for x in 0..16 {
            let i = (y * 16 + x) * 4;
            let edge = x.min(15 - x).min(y.min(15 - y));
            let cx = x as i32 - 8;
            let cy = y as i32 - 8;
            let bore = cx.abs().max(cy.abs());
            let [mut r, mut g, mut b] = color;
            if edge == 0 {
                r /= 3;
                g /= 3;
                b /= 3;
            } else if edge == 1 {
                r = r.saturating_sub(50);
                g = g.saturating_sub(50);
                b = b.saturating_sub(50);
            } else if bore <= 2 {
                r = r.saturating_sub(70);
                g = g.saturating_sub(70);
                b = b.saturating_sub(70);
            } else if bore == 3 {
                r /= 2;
                g /= 2;
                b /= 2;
            } else if x <= 4 || y <= 4 {
                r = r.saturating_add(40);
                g = g.saturating_add(40);
                b = b.saturating_add(28);
            } else if x >= 11 || y >= 11 {
                r = r.saturating_sub(28);
                g = g.saturating_sub(28);
                b = b.saturating_sub(28);
            }
            rgba[i] = r;
            rgba[i + 1] = g;
            rgba[i + 2] = b;
            rgba[i + 3] = 255;
        }
    }
    rgba
}

/// RGBA PNG, 8-bit, uncompressed.
#[must_use]
pub fn encode(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity(((width as usize) * 4 + 1) * height as usize);
    for y in 0..height as usize {
        raw.push(0);
        let start = y * width as usize * 4;
        raw.extend_from_slice(&rgba[start..start + width as usize * 4]);
    }
    let mut png = Vec::from(*b"\x89PNG\r\n\x1a\n");
    write_chunk(&mut png, *b"IHDR", &{
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&width.to_be_bytes());
        ihdr.extend_from_slice(&height.to_be_bytes());
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
        ihdr
    });
    write_chunk(&mut png, *b"IDAT", &zlib_store(&raw));
    write_chunk(&mut png, *b"IEND", &[]);
    png
}

fn write_chunk(out: &mut Vec<u8>, ty: [u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(&ty);
    out.extend_from_slice(data);
    let mut crc_in = Vec::with_capacity(4 + data.len());
    crc_in.extend_from_slice(&ty);
    crc_in.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_in).to_be_bytes());
}

fn zlib_store(data: &[u8]) -> Vec<u8> {
    let mut o = vec![0x78, 0x01];
    let mut i = 0;
    while i < data.len() {
        let n = (data.len() - i).min(65535);
        let last = i + n == data.len();
        o.push(u8::from(last));
        let n16 = n as u16;
        o.extend_from_slice(&n16.to_le_bytes());
        o.extend_from_slice(&(!n16).to_le_bytes());
        o.extend_from_slice(&data[i..i + n]);
        i += n;
    }
    o.extend_from_slice(&adler32(data).to_be_bytes());
    o
}

fn adler32(data: &[u8]) -> u32 {
    let mut a = 1u32;
    let mut b = 0u32;
    for &d in data {
        a = (a + u32::from(d)) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let bit = crc & 1;
            crc >>= 1;
            if bit != 0 {
                crc ^= 0xEDB8_8320;
            }
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_has_signature() {
        let p = chest_16([0xC4, 0x7A, 0x3A], false);
        assert_eq!(&p[..8], b"\x89PNG\r\n\x1a\n");
        assert!(p.len() > 32);
    }

    #[test]
    fn pipe_16_is_opaque_with_rim() {
        let pix = pipe_rgba([0xE0, 0x40, 0x38]);
        assert!(pix.chunks(4).all(|p| p[3] == 255), "no transparent padding");
        let corner = [pix[0], pix[1], pix[2]];
        let fill = {
            let i = (8 * 16 + 5) * 4;
            [pix[i], pix[i + 1], pix[i + 2]]
        };
        assert_ne!(corner, fill, "rim darker than body");
        let p = pipe_16([0xE0, 0x40, 0x38]);
        assert_eq!(&p[..8], b"\x89PNG\r\n\x1a\n");
    }
}
