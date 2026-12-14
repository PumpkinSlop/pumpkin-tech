//! 16×16 RGBA PNG encoder (uncompressed DEFLATE). No image crate.
//!
//! Chest faces are original PumpkinSlop pixel art in the *style* of Iron Chests
//! (metal plates, rivets, dark frame, latch). They are not copies of the
//! GPL-3.0 Iron Chests PNGs.

/// Solid 16×16 PNG, RGB `color`, full alpha, darkened border.
#[must_use]
pub fn solid_16(color: [u8; 3]) -> Vec<u8> {
    chest_16(color, false)
}

/// Chest **front** 16×16 (lid, seam, plates, rivets, latch).
#[must_use]
pub fn chest_16(color: [u8; 3], crystal: bool) -> Vec<u8> {
    encode(16, 16, &chest_face(color, crystal, Face::Front))
}

/// Chest **side** 16×16: same plates and seam, no latch.
#[must_use]
pub fn chest_side_16(color: [u8; 3], crystal: bool) -> Vec<u8> {
    encode(16, 16, &chest_face(color, crystal, Face::Side))
}

/// Chest **lid top** 16×16: plate with rivets.
#[must_use]
pub fn chest_top_16(color: [u8; 3], crystal: bool) -> Vec<u8> {
    encode(16, 16, &chest_face(color, crystal, Face::Top))
}

/// Chest **underside** 16×16: darker plate, no rivets.
#[must_use]
pub fn chest_bottom_16(color: [u8; 3], crystal: bool) -> Vec<u8> {
    encode(16, 16, &chest_face(color, crystal, Face::Bottom))
}

/// Chest **interior** 16×16: opaque dark well, metal rim. Body floor and lid underside.
/// Always opaque so an open chest is solid from every angle (crystal included).
#[must_use]
pub fn chest_inside_16(color: [u8; 3]) -> Vec<u8> {
    encode(16, 16, &chest_inside_rgba(color))
}

/// Upgrade item 16×16: mini chest in `to` metal, `from` band, chevron.
#[must_use]
pub fn upgrade_16(from: [u8; 3], to: [u8; 3]) -> Vec<u8> {
    encode(16, 16, &upgrade_rgba(from, to))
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Face {
    Front,
    Side,
    Top,
    Bottom,
}

struct Swatch {
    fill: [u8; 3],
    dark: [u8; 3],
    light: [u8; 3],
    frame: [u8; 3],
    rivet: [u8; 3],
    latch: [u8; 3],
    latch_hi: [u8; 3],
    seam: [u8; 3],
    alpha: u8,
}

fn mul(c: [u8; 3], n: i32) -> [u8; 3] {
    [
        ((i32::from(c[0]) * n / 256).clamp(0, 255) as u8),
        ((i32::from(c[1]) * n / 256).clamp(0, 255) as u8),
        ((i32::from(c[2]) * n / 256).clamp(0, 255) as u8),
    ]
}

fn add(c: [u8; 3], d: i32) -> [u8; 3] {
    [
        (i32::from(c[0]) + d).clamp(0, 255) as u8,
        (i32::from(c[1]) + d).clamp(0, 255) as u8,
        (i32::from(c[2]) + d).clamp(0, 255) as u8,
    ]
}

fn swatch(color: [u8; 3], crystal: bool) -> Swatch {
    Swatch {
        fill: color,
        dark: mul(color, 140),
        light: add(color, 36),
        frame: mul(color, 90),
        rivet: mul(color, 70),
        latch: mul(color, 60),
        latch_hi: add(mul(color, 110), 28),
        seam: mul(color, 80),
        alpha: if crystal { 168 } else { 255 },
    }
}

fn put(buf: &mut [u8], x: i32, y: i32, rgb: [u8; 3], a: u8) {
    if !(0..16).contains(&x) || !(0..16).contains(&y) {
        return;
    }
    let i = (y as usize * 16 + x as usize) * 4;
    buf[i] = rgb[0];
    buf[i + 1] = rgb[1];
    buf[i + 2] = rgb[2];
    buf[i + 3] = a;
}

fn fill(buf: &mut [u8], x0: i32, y0: i32, x1: i32, y1: i32, rgb: [u8; 3], a: u8) {
    for y in y0..y1 {
        for x in x0..x1 {
            put(buf, x, y, rgb, a);
        }
    }
}

fn rivet(buf: &mut [u8], x: i32, y: i32, s: &Swatch) {
    put(buf, x, y, s.light, 255);
    put(buf, x + 1, y, s.rivet, 255);
    put(buf, x, y + 1, s.rivet, 255);
}

fn chest_face(color: [u8; 3], crystal: bool, face: Face) -> [u8; 16 * 16 * 4] {
    let s = swatch(color, crystal);
    let mut buf = [0u8; 16 * 16 * 4];
    let a = s.alpha;
    match face {
        Face::Top | Face::Bottom => {
            let body = if face == Face::Bottom {
                mul(s.fill, 120)
            } else {
                s.fill
            };
            fill(&mut buf, 0, 0, 16, 16, s.frame, 255);
            fill(&mut buf, 1, 1, 15, 15, body, a);
            fill(&mut buf, 1, 1, 15, 2, s.light, a);
            fill(&mut buf, 1, 1, 2, 15, s.light, a);
            fill(&mut buf, 14, 1, 15, 15, s.dark, a);
            fill(&mut buf, 1, 14, 15, 15, s.dark, a);
            if face == Face::Top {
                for (x, y) in [(2, 2), (13, 2), (2, 13), (13, 13)] {
                    rivet(&mut buf, x, y, &s);
                }
            }
        }
        Face::Front | Face::Side => {
            fill(&mut buf, 0, 0, 16, 16, s.frame, 255);
            fill(&mut buf, 1, 1, 15, 6, add(s.fill, 18), a);
            fill(&mut buf, 1, 1, 15, 2, s.light, a);
            fill(&mut buf, 1, 1, 2, 6, s.light, a);
            fill(&mut buf, 14, 1, 15, 6, s.dark, a);
            fill(&mut buf, 2, 3, 14, 4, s.dark, a);
            rivet(&mut buf, 2, 2, &s);
            rivet(&mut buf, 12, 2, &s);
            fill(&mut buf, 1, 5, 15, 7, s.seam, 255);
            fill(&mut buf, 1, 6, 15, 7, s.light, a);
            fill(&mut buf, 1, 7, 15, 15, s.fill, a);
            fill(&mut buf, 1, 7, 2, 15, s.light, a);
            fill(&mut buf, 14, 7, 15, 15, s.dark, a);
            fill(&mut buf, 1, 14, 15, 15, s.frame, 255);
            fill(&mut buf, 2, 10, 14, 11, s.dark, a);
            rivet(&mut buf, 2, 8, &s);
            rivet(&mut buf, 12, 8, &s);
            rivet(&mut buf, 2, 12, &s);
            rivet(&mut buf, 12, 12, &s);
            if face == Face::Front {
                fill(&mut buf, 7, 4, 9, 9, s.latch, 255);
                put(&mut buf, 7, 4, s.latch_hi, 255);
                put(&mut buf, 8, 4, s.latch_hi, 255);
                put(&mut buf, 7, 5, s.latch_hi, 255);
                put(&mut buf, 8, 8, s.frame, 255);
                put(&mut buf, 7, 8, s.frame, 255);
            }
        }
    }
    buf
}

fn chest_inside_rgba(color: [u8; 3]) -> [u8; 16 * 16 * 4] {
    let s = swatch(color, false);
    let well = mul(s.fill, 48);
    let deep = mul(s.fill, 32);
    let mut buf = [0u8; 16 * 16 * 4];
    fill(&mut buf, 0, 0, 16, 16, s.frame, 255);
    fill(&mut buf, 1, 1, 15, 15, well, 255);
    fill(&mut buf, 2, 2, 14, 14, deep, 255);
    fill(&mut buf, 1, 1, 15, 2, mul(s.frame, 140), 255);
    fill(&mut buf, 1, 1, 2, 15, mul(s.frame, 140), 255);
    fill(&mut buf, 14, 1, 15, 15, mul(s.frame, 70), 255);
    fill(&mut buf, 1, 14, 15, 15, mul(s.frame, 70), 255);
    buf
}

fn upgrade_rgba(from: [u8; 3], to: [u8; 3]) -> [u8; 16 * 16 * 4] {
    let s = swatch(to, false);
    let src = swatch(from, false);
    let mut buf = [0u8; 16 * 16 * 4];
    fill(&mut buf, 0, 0, 16, 16, [0, 0, 0], 0);
    // from-tier chip
    fill(&mut buf, 1, 12, 5, 15, src.frame, 255);
    fill(&mut buf, 2, 13, 4, 14, src.fill, 255);
    // to-tier mini chest
    fill(&mut buf, 3, 2, 13, 12, s.frame, 255);
    fill(&mut buf, 4, 3, 12, 6, add(s.fill, 18), 255);
    fill(&mut buf, 4, 6, 12, 7, s.seam, 255);
    fill(&mut buf, 4, 7, 12, 11, s.fill, 255);
    rivet(&mut buf, 4, 3, &s);
    rivet(&mut buf, 10, 3, &s);
    fill(&mut buf, 7, 5, 9, 8, s.latch, 255);
    put(&mut buf, 7, 5, s.latch_hi, 255);
    put(&mut buf, 8, 5, s.latch_hi, 255);
    // chevron >
    for (x, y) in [(12, 7), (13, 8), (12, 9), (13, 7), (13, 9)] {
        put(&mut buf, x, y, s.light, 255);
    }
    buf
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

    #[test]
    fn chest_front_has_latch_and_frame() {
        let pix = chest_face([0xA8, 0xB0, 0xB8], false, Face::Front);
        let px = |x: usize, y: usize| {
            let i = (y * 16 + x) * 4;
            [pix[i], pix[i + 1], pix[i + 2], pix[i + 3]]
        };
        assert_eq!(px(0, 0)[3], 255, "frame opaque");
        let latch = px(7, 5);
        let body = px(4, 9);
        assert_ne!(&latch[..3], &body[..3], "latch contrasts body");
        let side = chest_face([0xA8, 0xB0, 0xB8], false, Face::Side);
        let si = (5 * 16 + 7) * 4;
        assert_ne!(
            [side[si], side[si + 1], side[si + 2]],
            [latch[0], latch[1], latch[2]],
            "side has no latch"
        );
    }

    #[test]
    fn crystal_fill_is_translucent_frame_opaque() {
        let pix = chest_face([0xC8, 0xF0, 0xF8], true, Face::Front);
        let fill_a = pix[(9 * 16 + 4) * 4 + 3];
        let frame_a = pix[3];
        assert!(fill_a < 255 && fill_a > 0);
        assert_eq!(frame_a, 255);
    }

    #[test]
    fn chest_inside_is_opaque_and_darker_than_fill() {
        let pix = chest_inside_rgba([0xA8, 0xB0, 0xB8]);
        assert!(
            pix.chunks(4).all(|p| p[3] == 255),
            "interior never translucent"
        );
        let well = {
            let i = (8 * 16 + 8) * 4;
            [pix[i], pix[i + 1], pix[i + 2]]
        };
        let fill = [0xA8, 0xB0, 0xB8];
        assert!(
            well[0] < fill[0] && well[1] < fill[1] && well[2] < fill[2],
            "well darker than metal"
        );
        let crystal = chest_inside_rgba([0xC8, 0xF0, 0xF8]);
        assert_eq!(crystal[(8 * 16 + 8) * 4 + 3], 255);
    }

    #[test]
    fn upgrade_has_transparent_corners() {
        let pix = upgrade_rgba([0x6B, 0x4A, 0x2A], [0xA8, 0xB0, 0xB8]);
        assert_eq!(pix[3], 0);
        assert_eq!(pix[(15 * 16 + 15) * 4 + 3], 0);
        assert_eq!(pix[(4 * 16 + 6) * 4 + 3], 255);
    }

    #[test]
    fn dump_chest_previews() {
        let Ok(dir) = std::env::var("CURSOR_ARTIFACTS") else {
            return;
        };
        let tiers: &[(&str, [u8; 3], bool)] = &[
            ("copper_chest", [0xC4, 0x7A, 0x3A], false),
            ("iron_chest", [0xA8, 0xB0, 0xB8], false),
            ("gold_chest", [0xE8, 0xC4, 0x3A], false),
            ("diamond_chest", [0x4A, 0xE0, 0xE8], false),
            ("crystal_chest", [0xC8, 0xF0, 0xF8], true),
            ("obsidian_chest", [0x2A, 0x1A, 0x3A], false),
        ];
        for (name, color, crystal) in tiers {
            std::fs::write(format!("{dir}/{name}.png"), chest_16(*color, *crystal)).unwrap();
            std::fs::write(
                format!("{dir}/{name}_top.png"),
                chest_top_16(*color, *crystal),
            )
            .unwrap();
            std::fs::write(format!("{dir}/{name}_inside.png"), chest_inside_16(*color)).unwrap();
        }
        std::fs::write(
            format!("{dir}/wood_iron_upgrade.png"),
            upgrade_16([0x6B, 0x4A, 0x2A], [0xA8, 0xB0, 0xB8]),
        )
        .unwrap();
        std::fs::write(
            format!("{dir}/gold_diamond_upgrade.png"),
            upgrade_16([0xE8, 0xC4, 0x3A], [0x4A, 0xE0, 0xE8]),
        )
        .unwrap();
    }
}
