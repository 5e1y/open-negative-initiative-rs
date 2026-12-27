//! A file written as its bands come back from the render: each laid, converted and compressed alone, then joined, so
//! neither the frame nor its samples are ever held whole.

use crate::{ExifMetadata, Failure, Format, Image, Settings, converted, jpeg, metadata, strips, tiff};
use oni_colour::{PaperCorrection, Quantised, Space};

/// One band of the file, compressed.
pub enum Strip {
    Jpeg(Vec<u8>),
    /// The TIFF's own strips, several a band.
    Tiff(Vec<Vec<u8>>),
}

/// The rows of each band when the file can be written as its bands come back: at full size in a space of its own curve,
/// no gain map, so each band laid, converted and compressed alone gives the pixels one pass does.
pub fn streamed_rows(export: &Settings, width: usize, height: usize, wanted: usize) -> Option<usize> {
    if export.resize.scale(width as f64, height as f64) < 1.0 || matches!(export.space(), Space::Profile(_)) {
        return None;
    }
    match export.format() {
        Format::Tiff16 => Some(tiff::rows(width, 16, wanted)),
        Format::Jpeg => {
            let icc = export.space().icc_data()?.len();
            (!export.writes_gain_map() && jpeg::fits(width, height, icc)).then(|| strips::rows(width, export.jpeg_quality, wanted))
        }
    }
}

/// One band of `streamed_rows` rows as its strip of the file: its paper laid, converted, compressed; a JPEG's first
/// band carries the file's profile and its line's metadata.
pub fn strip_bytes(mut band: Image, rows: usize, first: bool, paper: &PaperCorrection, export: &Settings, metadata: &ExifMetadata) -> Result<Strip, Failure> {
    oni_colour::paper::laid(paper, &mut band.pixels, export.space());
    let rendered = converted(&band, export)?;
    drop(band);
    let eight = match &rendered.pixels {
        Quantised::Eight(eight) => eight,
        sixteen => return Ok(Strip::Tiff(tiff::strips(rendered.width, sixteen, export.compress_tiff))),
    };
    let (primary, exif) = metadata::stated(metadata);
    let head = first.then_some(strips::Head { icc: &rendered.icc, primary: &primary, exif: &exif });
    strips::strip(rendered.width, rows, eight, export.jpeg_quality, head).map(Strip::Jpeg).ok_or(BROKEN)
}

const BROKEN: Failure = Failure::Write(std::io::ErrorKind::InvalidData);

/// The strips of a frame `width` × `height`, in order, joined into its file.
pub fn joined(strips: Vec<Strip>, (width, height): (usize, usize), export: &Settings, metadata: &ExifMetadata) -> Result<Vec<u8>, Failure> {
    let (mut jpegs, mut tiffs) = (Vec::new(), Vec::new());
    for strip in strips {
        match strip {
            Strip::Jpeg(one) => jpegs.push(one),
            Strip::Tiff(some) => tiffs.extend(some),
        }
    }
    if export.format() == Format::Jpeg {
        return strips::joined(&jpegs, height).ok_or(BROKEN);
    }
    let icc = export.space().icc_data().ok_or(Failure::Profile)?;
    let (primary, exif) = metadata::stated(metadata);
    tiff::joined(width, height, tiffs, export.compress_tiff, &icc, &primary, &exif).ok_or(BROKEN)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A TIFF written band by band is, byte for byte, the one written whole, compressed or not.
    #[test]
    fn a_tiff_written_by_bands_is_the_file_written_whole() {
        // Wide enough for a TIFF strip of a few rows, so a band holds several and the last is short.
        let (w, h) = (20_011, 41);
        let pixels: Vec<f32> = (0..w * h * 4).map(|i| if i % 4 == 3 { 1.0 } else { ((i * 7919) % 1021) as f32 / 1020.0 }).collect();
        let full = Image { width: w, height: h, pixels };
        let mut export = Settings::default();
        export.set_space(Space::Srgb);
        export.set_format(Format::Tiff16);
        let line = ExifMetadata { artist: "A".into(), ..ExifMetadata::default() };
        let paper = PaperCorrection::default();
        for compress in [true, false] {
            export.compress_tiff = compress;
            let whole = crate::file_bytes(full.clone(), &paper, &export, &line).unwrap();
            let rows = streamed_rows(&export, w, h, 15).unwrap();
            assert!(rows > 6 && h > 2 * rows && !h.is_multiple_of(rows), "{rows}");
            let banded = |order: &[usize]| {
                let bands: Vec<&[f32]> = full.pixels.chunks(rows * w * 4).collect();
                let strips = order.iter().map(|&k| {
                    let band = Image { width: w, height: bands[k].len() / (w * 4), pixels: bands[k].to_vec() };
                    strip_bytes(band, rows, k == 0, &paper, &export, &line).unwrap()
                });
                joined(strips.collect(), (w, h), &export, &line).unwrap()
            };
            let order: Vec<usize> = (0..h.div_ceil(rows)).collect();
            assert!(banded(&order) == whole, "compressed {compress}");
            // Twin: two bands swapped are another file.
            let swapped: Vec<usize> = [1, 0].into_iter().chain(2..order.len()).collect();
            assert!(banded(&swapped) != whole);
        }
        // A frame resized, or in a profile's own space, is written whole.
        export.resize = crate::Resize::LongestEdge(2000);
        assert_eq!(streamed_rows(&export, w, h, 15), None);
    }
}
