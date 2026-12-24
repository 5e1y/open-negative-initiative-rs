//! The EXIF capture date of a file, `DateTimeOriginal` as stored, read from the TIFF structure its
//! bytes carry: a TIFF-based RAW, a TIFF, a JPEG, a RAF, a CR3, a HEIF or AVIF, a PNG.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

mod containers;

const EXIF_IFD: u16 = 0x8769;
const DATE_TIME_ORIGINAL: u16 = 0x9003;
const ASCII: u16 = 2;

/// Positioned reads in one byte order, offsets counted from the TIFF header at `base`.
struct Reader {
    file: File,
    base: u64,
    little: bool,
}

impl Reader {
    fn bytes(&mut self, at: u64, count: usize) -> Option<Vec<u8>> {
        self.file.seek(SeekFrom::Start(self.base.checked_add(at)?)).ok()?;
        let mut out = vec![0; count];
        self.file.read_exact(&mut out).ok()?;
        Some(out)
    }

    fn u16(&mut self, at: u64) -> Option<u16> {
        let b = self.bytes(at, 2)?;
        Some(if self.little { u16::from_le_bytes([b[0], b[1]]) } else { u16::from_be_bytes([b[0], b[1]]) })
    }

    fn u32(&mut self, at: u64) -> Option<u32> {
        let b = self.bytes(at, 4)?;
        let b = [b[0], b[1], b[2], b[3]];
        Some(if self.little { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) })
    }

    /// The directory entry `tag` of the IFD at `offset`: its type, count and the offset of its value.
    fn entry(&mut self, offset: u64, tag: u16) -> Option<(u16, u32, u64)> {
        let count = self.u16(offset)?;
        for i in 0..u64::from(count) {
            let at = offset + 2 + i * 12;
            if self.u16(at)? == tag {
                let kind = self.u16(at + 2)?;
                let n = self.u32(at + 4)?;
                let size = if kind == ASCII { u64::from(n) } else { 4 };
                let value = if size <= 4 { at + 8 } else { u64::from(self.u32(at + 8)?) };
                return Some((kind, n, value));
            }
        }
        None
    }

    /// The first number of the entry `tag` of the IFD at `offset`, a whole one or a fraction.
    fn number(&mut self, offset: u64, tag: u16) -> Option<f64> {
        let (kind, count, value) = self.entry(offset, tag).filter(|(_, count, _)| *count > 0)?;
        // Past four bytes the value field holds an offset: a fraction's eight always, two whole numbers or more too.
        let far = |size: u32| count * size > 4;
        let at = |r: &mut Reader, far: bool| if far { r.u32(value).map(u64::from) } else { Some(value) };
        match kind {
            SHORT => at(self, far(2)).and_then(|p| self.u16(p)).map(f64::from),
            LONG => at(self, far(4)).and_then(|p| self.u32(p)).map(f64::from),
            RATIONAL => {
                let p = u64::from(self.u32(value)?);
                let (n, d) = (self.u32(p)?, self.u32(p + 4)?);
                (d != 0).then(|| f64::from(n) / f64::from(d))
            }
            _ => None,
        }
    }
}

/// Where a file's TIFF header sits, and whether its first directory is IFD0 or EXIF's own.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Found {
    /// IFD0 first, pointing to the EXIF IFD: a TIFF, a JPEG's APP1, a HEIF item, a PNG chunk.
    Tiff(u64),
    /// The EXIF IFD first, as a CR3's `CMT2` box stores it.
    Exif(u64),
}

/// The file's first directory and its EXIF one, wherever its container keeps the TIFF structure; each none where it has none.
fn directories(path: &Path) -> Option<(Reader, Option<u64>, Option<u64>)> {
    let mut file = File::open(crate::cut::source(path)).ok()?;
    let found = containers::locate(&mut file)?;
    let base = match found {
        Found::Tiff(base) | Found::Exif(base) => base,
    };
    let mut reader = Reader { file, base, little: true };
    let order = reader.bytes(0, 4)?;
    reader.little = match &order[..2] {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    // 42 is TIFF; RW2 writes 0x55, ORF "RO" or "RS", all with the same directories after.
    let magic = reader.u16(2)?;
    if ![42, 0x55, 0x4F52, 0x5352].contains(&magic) {
        return None;
    }
    let first = u64::from(reader.u32(4)?);
    if matches!(found, Found::Exif(_)) {
        return Some((reader, None, Some(first)));
    }
    let exif = reader.entry(first, EXIF_IFD).and_then(|(_, _, pointer)| reader.u32(pointer)).map(u64::from);
    Some((reader, Some(first), exif))
}

/// Whether `text` opens on a year, a month and a day set apart by `mark`.
fn dated(text: &str, mark: u8) -> bool {
    let b = text.as_bytes();
    b.len() >= 10 && b[4] == mark && b[7] == mark && [0..4, 5..7, 8..10].into_iter().all(|r| b[r].iter().all(u8::is_ascii_digit))
}

/// Two digits at `at` read as a number from `least` to `most`.
fn two(text: &str, at: usize, least: u32, most: u32) -> Option<u32> {
    let b = text.as_bytes().get(at..at + 2)?;
    let n = b.iter().all(u8::is_ascii_digit).then(|| u32::from(b[0] - b'0') * 10 + u32::from(b[1] - b'0'))?;
    (least..=most).contains(&n).then_some(n)
}

/// A date in EXIF's nineteen characters, the only form a line keeps: a day, dashed or in EXIF's
/// colons, then its time to the minute or second, midnight when none. Empty stays empty.
pub fn date_of(text: &str) -> Option<String> {
    let t = text.trim();
    if t.is_empty() {
        return Some(String::new());
    }
    if !(dated(t, b'-') || dated(t, b':')) {
        return None;
    }
    let (month, day) = (two(t, 5, 1, 12)?, two(t, 8, 1, 31)?);
    let (hour, minute, second) = match t.len() {
        10 => (0, 0, 0),
        16 | 19 if t.as_bytes()[10] == b' ' && t.as_bytes()[13] == b':' => {
            let second = if t.len() == 19 { (t.as_bytes()[16] == b':').then(|| two(t, 17, 0, 59))?? } else { 0 };
            (two(t, 11, 0, 23)?, two(t, 14, 0, 59)?, second)
        }
        _ => return None,
    };
    Some(format!("{}:{month:02}:{day:02} {hour:02}:{minute:02}:{second:02}", &t[0..4]))
}

/// A date read from a sidecar or a scan, as a line keeps it: what reads as no date is none.
pub fn settled_date(text: &str) -> String {
    date_of(text).unwrap_or_default()
}

/// `DateTimeOriginal` as the file stores it (`2026:06:18 14:32:10`), `None` when it carries none.
pub fn capture_date(path: &Path) -> Option<String> {
    let (mut reader, _, exif) = directories(path)?;
    let (kind, count, value) = reader.entry(exif?, DATE_TIME_ORIGINAL)?;
    if kind != ASCII || count == 0 || count > 64 {
        return None;
    }
    let raw = reader.bytes(value, count as usize)?;
    let text = raw.split(|&b| b == 0).next().unwrap_or(&[]);
    let text = String::from_utf8_lossy(text).into_owned();
    (!text.is_empty()).then_some(text)
}

const EXPOSURE_TIME: u16 = 0x829A;
const F_NUMBER: u16 = 0x829D;
const ISO_SPEED_RATINGS: u16 = 0x8827;
const SHORT: u16 = 3;
const LONG: u16 = 4;
const RATIONAL: u16 = 5;

/// What a file tells of its exposure: the shutter in seconds, the f-number, the ISO, each none where it is not told.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Exposure {
    pub shutter: Option<f64>,
    pub aperture: Option<f64>,
    pub iso: Option<f64>,
}

/// The file's exposure, read in its EXIF directory, else in its first one, where Android writes a DNG's.
pub fn exposure(path: &Path) -> Exposure {
    let Some((mut reader, first, exif)) = directories(path) else { return Exposure::default() };
    let mut number = |tag: u16| [exif, first].into_iter().flatten().find_map(|at| reader.number(at, tag)).filter(|v| *v > 0.0);
    Exposure { shutter: number(EXPOSURE_TIME), aperture: number(F_NUMBER), iso: number(ISO_SPEED_RATINGS) }
}

#[cfg(test)]
mod tests;
