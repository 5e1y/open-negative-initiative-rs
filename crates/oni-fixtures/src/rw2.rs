//! A synthetic Lumix S1R RW2, blocks of 11 pixels in 16 bytes, written here so a check unpacks one with no RAW at hand.

use std::path::Path;

/// `path` written as an RW2 of `blocks * 11` by `rows` pixels, its bits scattered, some blocks blank so zeros lie side by side.
pub fn rw2_of(path: &Path, blocks: usize, rows: usize) {
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let mut data = Vec::with_capacity(blocks * rows * 16);
    for _ in 0..blocks * rows {
        let (blank, bits) = (next() % 7 == 0, [next().to_le_bytes(), next().to_le_bytes()].concat());
        data.extend(bits.iter().map(|b| if blank { 0 } else { *b }));
    }
    let (short, long) = (3u16, 4u16);
    let (width, height) = ((blocks * 11) as u32, rows as u32);
    let (make, model) = (b"Panasonic\0", b"DC-S1R\0\0");
    const AT: u32 = 512;
    let words: [(u16, u16, u32); 18] = [
        (0x02, short, width),
        (0x03, short, height),
        (0x04, short, 8),
        (0x05, short, 8),
        (0x06, short, height - 8),
        (0x07, short, width - 8),
        (0x09, short, 1),
        (0x0a, short, 14),
        (0x0e, short, 16383),
        (0x0f, short, 16383),
        (0x10, short, 16383),
        (0x17, short, 100),
        (0x1c, short, 512),
        (0x1d, short, 512),
        (0x1e, short, 512),
        (0x2d, short, 6),
        (0x117, long, data.len() as u32),
        (0x118, long, AT),
    ];
    let count = words.len() as u16 + 3;
    let extra = 8 + 2 + 12 * u32::from(count) + 4;
    let mut entries: Vec<(u16, u16, u32, u32)> = words.iter().map(|&(tag, kind, v)| (tag, kind, 1, v)).collect();
    entries.push((0x01, 7, 4, u32::from_le_bytes(*b"0400")));
    entries.push((0x10f, 2, make.len() as u32, extra));
    entries.push((0x110, 2, model.len() as u32, extra + make.len() as u32));
    entries.sort_by_key(|e| e.0);
    let mut out = b"IIU\0\x08\0\0\0".to_vec();
    out.extend(count.to_le_bytes());
    for (tag, kind, n, value) in entries {
        out.extend(tag.to_le_bytes());
        out.extend(kind.to_le_bytes());
        out.extend(n.to_le_bytes());
        out.extend(value.to_le_bytes());
    }
    out.extend([0; 4]);
    out.extend(make);
    out.extend(model);
    out.resize(AT as usize, 0);
    out.extend(data);
    std::fs::write(path, out).unwrap();
}
