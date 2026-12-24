//! A synthetic mosaic DNG LibRaw reads as a camera's file, written here so the checks of several crates share it.

use std::path::Path;

pub const MOSAIC_W: usize = 96;
pub const MOSAIC_H: usize = 64;

/// The Z f's matrix as LibRaw's table holds it, XYZ at D65 to its channels by rows.
pub const Z_F_MATRIX: [f64; 9] = [1.1607, -0.4491, -0.0977, -0.4522, 1.246, 0.2304, -0.0458, 0.1519, 0.7616];

pub type Tag = (u16, u16, u32, Vec<u8>);

/// Appends one directory, its long values and its strip, `273` pointing at the strip; the next
/// directory follows when `more`.
pub fn directory(out: &mut Vec<u8>, tags: &[Tag], strip: &[u8], more: bool) {
    let long = |v: usize| (v as u32).to_le_bytes();
    let start = out.len();
    let overflow_at = start + 2 + tags.len() * 12 + 4;
    let strip_at = overflow_at + tags.iter().filter(|t| t.3.len() > 4).map(|t| t.3.len()).sum::<usize>();
    let next = (strip_at + strip.len() + 1) & !1;
    out.extend((tags.len() as u16).to_le_bytes());
    let mut extra = Vec::new();
    for (id, kind, count, value) in tags {
        let value = if *id == 273 { long(strip_at).to_vec() } else { value.clone() };
        out.extend(id.to_le_bytes());
        out.extend(kind.to_le_bytes());
        out.extend(count.to_le_bytes());
        if value.len() <= 4 {
            out.extend(&value);
            out.extend(vec![0; 4 - value.len()]);
        } else {
            out.extend(long(overflow_at + extra.len()));
            extra.extend(value);
        }
    }
    out.extend(long(if more { next } else { 0 }));
    out.extend(extra);
    out.extend(strip);
    out.resize(next, 0);
}

/// A 96 x 64 RGGB mosaic DNG in one uncompressed strip, named for the Z f, whose matrix LibRaw's table
/// holds, so it demosaics as a camera's file does; a 16 x 8 RGB preview follows it.
pub fn mosaic_dng(path: &Path) {
    mosaic(path, (MOSAIC_W, MOSAIC_H), Vec::new());
}

/// `mosaic_dng` of `w` by `h` pixels, its ramp the same across any size: a camera's own size measures what its decode costs.
pub fn mosaic_dng_of(path: &Path, w: usize, h: usize) {
    mosaic(path, (w, h), Vec::new());
}

/// `mosaic_dng_of` on an X-Trans sensor's 6 x 6 pattern, where a 2 x 2 block holds one green or more.
pub fn xtrans_dng_of(path: &Path, w: usize, h: usize) {
    let pattern = b"GGRGGBGGBGGRBRGRBGGGBGGRGGRGGBRBGBRG".map(|c| match c {
        b'R' => 0,
        b'G' => 1,
        _ => 2,
    });
    let told = vec![(33421, 3, 2, [6u16.to_le_bytes(), 6u16.to_le_bytes()].concat()), (33422, 1, 36, pattern.to_vec())];
    mosaic(path, (w, h), told);
}

/// `mosaic_dng` exposed `1 / shutter` second at f/5.6 and `iso`, told in its first directory as Android writes a DNG's.
pub fn exposed_dng(path: &Path, shutter: u32, iso: u16) {
    let over = |n: u32, d: u32| [n.to_le_bytes(), d.to_le_bytes()].concat();
    let told = vec![(33434, 5, 1, over(1, shutter)), (33437, 5, 1, over(56, 10)), (34855, 3, 1, iso.to_le_bytes().to_vec())];
    mosaic(path, (MOSAIC_W, MOSAIC_H), told);
}

/// `mosaic_dng` with `told` in its first directory, each tag in place of its own: another camera's name, another matrix.
pub fn told_dng(path: &Path, told: Vec<Tag>) {
    mosaic(path, (MOSAIC_W, MOSAIC_H), told);
}

/// `v` as SRATIONALs to the ten-thousandth, a colour matrix's values.
pub fn signed_rationals(v: &[f64]) -> Vec<u8> {
    v.iter().flat_map(|v| [((v * 10000.0).round() as i32).to_le_bytes(), 10000i32.to_le_bytes()].concat()).collect()
}

fn mosaic(path: &Path, (w, h): (usize, usize), told: Vec<Tag>) {
    let sample = |x: usize, y: usize| 2000 + x * MOSAIC_W / w * 300 + y * MOSAIC_H / h * 150 + ((y * w + x) * 7919) % 900;
    let pixels: Vec<u8> = (0..w * h).flat_map(|i| (sample(i % w, i / w) as u16).to_le_bytes()).collect();
    let preview: Vec<u8> = (0..16 * 8 * 3).map(|i| (i * 37 % 251) as u8).collect();
    let matrix = signed_rationals(&Z_F_MATRIX);
    let short = |v: u16| v.to_le_bytes().to_vec();
    let long = |v: usize| (v as u32).to_le_bytes().to_vec();
    let mut raw: Vec<Tag> = vec![
        (254, 4, 1, long(0)),
        (256, 4, 1, long(w)),
        (257, 4, 1, long(h)),
        (258, 3, 1, short(16)),
        (259, 3, 1, short(1)),
        (262, 3, 1, short(32803)),
        (271, 2, 18, b"NIKON CORPORATION\0".to_vec()),
        (272, 2, 10, b"NIKON Z f\0".to_vec()),
        (273, 4, 1, Vec::new()),
        (274, 3, 1, short(1)),
        (277, 3, 1, short(1)),
        (278, 4, 1, long(h)),
        (279, 4, 1, long(pixels.len())),
        (284, 3, 1, short(1)),
        (33421, 3, 2, [short(2), short(2)].concat()),
        (33422, 1, 4, vec![0, 1, 1, 2]),
        (50706, 1, 4, vec![1, 4, 0, 0]),
        (50708, 2, 10, b"Nikon Z f\0".to_vec()),
        (50717, 4, 1, long(65535)),
        (50721, 10, 9, matrix),
        (50778, 3, 1, short(21)),
    ];
    raw.retain(|t| told.iter().all(|n| n.0 != t.0));
    raw.extend(told);
    raw.sort_by_key(|t| t.0);
    let thumb: Vec<Tag> = vec![
        (254, 4, 1, long(1)),
        (256, 4, 1, long(16)),
        (257, 4, 1, long(8)),
        (258, 3, 3, [short(8), short(8), short(8)].concat()),
        (259, 3, 1, short(1)),
        (262, 3, 1, short(2)),
        (273, 4, 1, Vec::new()),
        (277, 3, 1, short(3)),
        (278, 4, 1, long(8)),
        (279, 4, 1, long(preview.len())),
        (284, 3, 1, short(1)),
    ];
    let mut out = b"II*\0".to_vec();
    out.extend(long(8));
    directory(&mut out, &raw, &pixels, true);
    directory(&mut out, &thumb, &preview, false);
    std::fs::write(path, out).unwrap();
}

