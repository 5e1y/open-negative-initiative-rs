//! A JPEG encoded in horizontal strips, each on a core of its own as its rows come back from the GPU, joined at
//! restart markers: a decoder resets its DC prediction at each, so the file decodes to the pixels one pass writes.

use jpeg_encoder::{ColorType, Encoder, SamplingFactor};

use crate::ifd::Directory;
use crate::jpeg::{exif_body, quality};

/// The encoder's MCU side at `quality`: it subsamples chroma 2 × 2 below 90, as `jpeg::encoded` leaves it.
fn mcu(quality: u8) -> usize {
    if quality < 90 { 16 } else { 8 }
}

fn sampling(quality: u8) -> SamplingFactor {
    if quality < 90 { SamplingFactor::F_2_2 } else { SamplingFactor::F_1_1 }
}

/// Rows a strip holds in a frame `width` wide: whole MCU rows, at most `wanted`, and few enough that a strip's MCUs
/// count within the restart interval's 16 bits.
pub fn rows(width: usize, quality_: f64, wanted: usize) -> usize {
    let side = mcu(quality(quality_));
    let per_row = width.div_ceil(side).max(1);
    let most = (usize::from(u16::MAX) / per_row).max(1);
    (wanted / side).clamp(1, most) * side
}

/// The restart interval of strips of `rows` rows: the MCUs of one strip, so a marker falls at each join alone.
fn interval(width: usize, rows: usize, q: u8) -> u16 {
    let side = mcu(q);
    u16::try_from(width.div_ceil(side) * rows.div_ceil(side)).unwrap_or(u16::MAX)
}

/// The metadata the first strip carries for the file.
pub struct Head<'a> {
    pub icc: &'a [u8],
    pub primary: &'a Directory,
    pub exif: &'a Directory,
}

/// Strip `pixels`, RGBA rows `width` wide, encoded alone; every strip but the last holds `rows` rows, and the first
/// carries `head`. Its file is whole, so a strip is checked as any JPEG is.
pub fn strip(width: usize, rows: usize, pixels: &[u8], quality_: f64, head: Option<Head<'_>>) -> Option<Vec<u8>> {
    let q = quality(quality_);
    let height = pixels.len() / (width * 4).max(1);
    if width == 0 || height == 0 || pixels.len() != width * height * 4 {
        return None;
    }
    let mut out = Vec::new();
    let mut encoder = Encoder::new(&mut out, q);
    encoder.set_sampling_factor(sampling(q));
    encoder.set_restart_interval(interval(width, rows, q));
    if let Some(h) = head {
        if let Some(body) = exif_body(h.primary, h.exif) {
            encoder.add_exif_metadata(&body).ok()?;
        }
        encoder.add_icc_profile(h.icc).ok()?;
    }
    encoder.encode(pixels, u16::try_from(width).ok()?, u16::try_from(height).ok()?, ColorType::Rgba).ok()?;
    Some(out)
}

/// Where `file`'s scan data begins, past its SOS header, and where its SOF's height lies.
fn scan(file: &[u8]) -> Option<(usize, Option<usize>)> {
    if file.get(..2)? != [0xFF, 0xD8] {
        return None;
    }
    let (mut at, mut height) = (2, None);
    loop {
        let (marker, length) = (*file.get(at + 1)?, usize::from(u16::from_be_bytes([*file.get(at + 2)?, *file.get(at + 3)?])));
        if *file.get(at)? != 0xFF {
            return None;
        }
        // SOF0 to SOF2: precision, then the height in two bytes.
        if (0xC0..=0xC2).contains(&marker) {
            height = Some(at + 5);
        }
        at += 2 + length;
        if marker == 0xDA {
            return Some((at, height));
        }
    }
}

/// The strips, in order, joined into one file `height` rows tall: the first's head and scan, then each next one's
/// scan behind the restart marker that ends the one before.
pub fn joined(strips: &[Vec<u8>], height: usize) -> Option<Vec<u8>> {
    joined_with(strips, height, true)
}

fn joined_with(strips: &[Vec<u8>], height: usize, markers: bool) -> Option<Vec<u8>> {
    let first = strips.first()?;
    let (_, sof) = scan(first)?;
    let ends = |s: &[u8]| s.len() >= 2 && s[s.len() - 2..] == [0xFF, 0xD9];
    if !ends(first) {
        return None;
    }
    let mut out = first[..first.len() - 2].to_vec();
    for (k, s) in strips.iter().enumerate().skip(1) {
        let (data, _) = scan(s)?;
        if !ends(s) {
            return None;
        }
        if markers {
            out.extend([0xFF, 0xD0 + ((k - 1) & 7) as u8]);
        }
        out.extend_from_slice(&s[data..s.len() - 2]);
    }
    out.extend([0xFF, 0xD9]);
    let at = sof?;
    out[at..at + 2].copy_from_slice(&u16::try_from(height).ok()?.to_be_bytes());
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame with detail at every scale and colour on every channel, so each block's DC and AC differ.
    fn frame(w: usize, h: usize) -> Vec<u8> {
        let mut p = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                let n = (x * 7919 + y * 104_729) % 251;
                p.extend([(x * 255 / w) as u8 ^ (n as u8 & 15), (y * 255 / h) as u8, ((x + y) % 256) as u8 ^ (n as u8), 255]);
            }
        }
        p
    }

    fn decoded(file: &[u8]) -> Vec<u8> {
        jpeg_decoder::Decoder::new(file).decode().expect("a whole JPEG")
    }

    fn whole(w: usize, h: usize, p: &[u8], q: f64) -> Vec<u8> {
        let mut out = Vec::new();
        Encoder::new(&mut out, quality(q)).encode(p, w as u16, h as u16, ColorType::Rgba).unwrap();
        out
    }

    fn in_strips(w: usize, h: usize, p: &[u8], q: f64, wanted: usize, markers: bool) -> Vec<u8> {
        let rows = rows(w, q, wanted);
        let (primary, exif) = (Directory::default(), Directory::default());
        let parts: Vec<Vec<u8>> = p
            .chunks(rows * w * 4)
            .enumerate()
            .map(|(i, band)| strip(w, rows, band, q, (i == 0).then_some(Head { icc: &[], primary: &primary, exif: &exif })).unwrap())
            .collect();
        joined_with(&parts, h, markers).unwrap()
    }

    #[test]
    fn a_frame_in_strips_decodes_to_the_pixels_one_pass_writes() {
        // Odd sizes, so the last strip and the right edge are partial MCUs, at both samplings.
        for (q, wanted) in [(0.85, 48), (0.85, 100), (0.95, 40)] {
            let (w, h) = (333, 251);
            let p = frame(w, h);
            let joined = in_strips(w, h, &p, q, wanted, true);
            assert_eq!(decoded(&joined), decoded(&whole(w, h, &p, q)), "quality {q}, strips of {wanted}");
            // Twin: joined without the restart markers, the next strip's DC reads off the last's, and the pixels move.
            let bare = in_strips(w, h, &p, q, wanted, false);
            let wrong = std::panic::catch_unwind(|| decoded(&bare)).map_or(true, |d| d != decoded(&whole(w, h, &p, q)));
            assert!(wrong, "a join without markers decoded as the whole frame at quality {q}");
        }
    }

    #[test]
    fn a_strip_holds_whole_mcu_rows_its_interval_can_count() {
        assert_eq!(rows(8368, 0.85, 1024), 1024);
        assert_eq!(rows(8368, 0.85, 1000), 992);
        // A frame 65,535 wide at 8 × 8 MCUs counts 8,192 MCUs a row: seven rows fit the interval's 16 bits.
        assert_eq!(rows(65535, 0.95, 1024), 56);
        assert!(interval(65535, rows(65535, 0.95, 1024), 95) < u16::MAX);
    }

    #[test]
    fn a_file_written_band_by_band_decodes_to_the_file_written_whole() {
        let (w, h) = (301, 197);
        let pixels: Vec<f32> = frame(w, h).iter().map(|v| f32::from(*v) / 255.0).collect();
        let full = crate::Image { width: w, height: h, pixels };
        let mut export = crate::Settings::default();
        export.set_space(oni_colour::Space::Srgb);
        export.set_format(crate::Format::Jpeg);
        let line = crate::ExifMetadata::default();
        let paper = crate::PaperCorrection::default();
        let whole = crate::file_bytes(full.clone(), &paper, &export, &line).unwrap();
        let rows = crate::streamed_rows(&export, w, h, 40).unwrap();
        let parts: Vec<Vec<u8>> = full
            .pixels
            .chunks(rows * w * 4)
            .enumerate()
            .map(|(k, band)| {
                let band = crate::Image { width: w, height: band.len() / (w * 4), pixels: band.to_vec() };
                crate::strip_bytes(band, rows, k == 0, &paper, &export, &line).unwrap()
            })
            .collect();
        assert!(parts.len() > 2);
        let joined = joined(&parts, h).unwrap();
        assert_eq!(decoded(&joined), decoded(&whole));
        // Twin: two bands swapped decode to other pixels.
        let mut shifted = parts.clone();
        shifted.swap(1, 2);
        assert_ne!(decoded(&joined_with(&shifted, h, true).unwrap()), decoded(&whole));
        // A TIFF, or a JPEG resized, is never written by bands.
        export.set_format(crate::Format::Tiff16);
        assert_eq!(crate::streamed_rows(&export, w, h, 40), None);
    }
}
