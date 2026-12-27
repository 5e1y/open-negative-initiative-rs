//! A file neither LibRaw nor the linear container reads, as ImageIO hands it to Core Image: its
//! encoded values on [0, 1], upright, its embedded profile, and whether it holds one grey channel.

use crate::{Frame, Linear, heif};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, codecs::tiff::TiffDecoder};
use image::imageops::thumbnail;
use shrink::shrunk;
use std::path::Path;

mod shrink;

pub struct Encoded {
    pub width: usize,
    pub height: usize,
    /// The upright file's own size, before any reduction.
    pub full: (usize, usize),
    /// Row-major RGBA, the file's own code values and its alpha, straight; a file with none reads 1.
    pub pixels: Vec<[f32; 4]>,
    /// The ICC profile the file embeds; `None` names nothing, read as the chosen encoding or sRGB.
    pub icc: Option<Vec<u8>>,
    pub grey: bool,
    /// A HDR gain map the file carries, left aside: its SDR picture alone is read.
    pub gain_map: bool,
}

/// A file whole, its codes turned into floats a run of rows at a time.
pub struct Held {
    pub frame: Frame,
    pub icc: Option<Vec<u8>>,
    pub grey: bool,
    pub gain_map: bool,
}

/// The rows each core turns into floats at a time.
const ROWS: usize = 64;

impl Held {
    /// `image`'s own codes.
    fn of((image, icc, grey): (DynamicImage, Option<Vec<u8>>, bool)) -> Held {
        let (w, h) = (image.width() as usize, image.height() as usize);
        let codes = move |from: usize, out: &mut [[f32; 4]]| {
            crate::frame::shared(w, out, |first, rows| {
                for (k, rows) in rows.chunks_mut(ROWS * w).enumerate() {
                    let run = image.crop_imm(0, (from + first + k * ROWS) as u32, w as u32, (rows.len() / w) as u32).to_rgba32f();
                    run.pixels().zip(rows).for_each(|(p, out)| *out = p.0);
                }
            });
        };
        Held { frame: Frame::new(w, h, codes), icc, grey, gain_map: false }
    }

    /// The picture reduced to `longest_side` when given, never past its own size.
    pub(crate) fn encoded(self, longest_side: Option<f64>) -> Encoded {
        let Held { frame, icc, grey, gain_map } = self;
        let full = (frame.width, frame.height);
        let scale = longest_side.map_or(1.0, |side| side / full.0.max(full.1) as f64);
        let Linear { width, height, pixels } = if scale < 1.0 && full.0 * full.1 > 0 {
            // In floats before any resampling: an 8-bit reduction would quantise what Core Image reads in floats.
            let [width, height] = [full.0, full.1].map(|n| ((n as f64 * scale).round() as usize).max(1));
            Linear { width, height, pixels: shrunk(&frame, width, height) }
        } else {
            frame.whole()
        };
        Encoded { width, height, full, pixels, icc, grey, gain_map }
    }
}

/// `read` of the whole file, its samples held as it gives them; a HEIF's cut from a scan in floats.
pub fn held(path: &Path) -> Option<Held> {
    if heif::claims(path) {
        return heif::held(path);
    }
    if let Some(part) = heif_part(path, None) {
        let Encoded { width, height, pixels, icc, grey, gain_map, .. } = part?;
        return Some(Held { frame: Linear { width, height, pixels }.into(), icc, grey, gain_map });
    }
    decoded(path, ALLOWED).map(Held::of)
}

/// `plainLinearReduced`'s thumbnail when `longest_side` is given: never past the file's own size,
/// sampled on its code values as ImageIO reduces before Core Image linearises; Catmull-Rom is the
/// filter nearest ImageIO's, 0.002 to 0.005 off on three scans, where a triangle is 0.002 to 0.006.
pub fn read(path: &Path, longest_side: Option<f64>) -> Option<Encoded> {
    if let Some(part) = heif_part(path, longest_side) {
        return part;
    }
    read_within(path, longest_side, ALLOWED)
}

/// A HEIF read no longer than `longest_side`, a picture cut from one taken out of its scan; none for another file.
fn heif_part(path: &Path, longest_side: Option<f64>) -> Option<Option<Encoded>> {
    let Some(cut) = oni_settings::cut::of(path) else { return heif::claims(path).then(|| heif::held(path).map(|h| h.encoded(longest_side))) };
    heif::claims(&cut.scan).then(|| {
        let whole = heif::size(&cut.scan)?;
        let mut e = heif::held(&cut.scan)?.encoded(longest_side.map(|s| crate::cut::side(&cut, whole, s)));
        let window = cut.frame.pixels((e.width, e.height));
        e.pixels = crate::cut::part(&e.pixels, e.width, window);
        (e.width, e.height, e.full) = (window.2, window.3, crate::cut::size(&cut, whole));
        Some(e)
    })
}

/// What one read may allocate: the reader's own 512 MB refuse a 45 Mpx 16-bit TIFF in one strip,
/// where ImageIO reads it; 4 GB is the export's budget.
const ALLOWED: u64 = 4 << 30;

fn read_within(path: &Path, longest_side: Option<f64>, allowed: u64) -> Option<Encoded> {
    decoded(path, allowed).map(|d| Held::of(d).encoded(longest_side))
}

/// The file read no longer than `longest_side` for a glance, boxed on its own samples before any float, as a picture
/// shown in 8 bits allows: the frame is never held in floats, a 20 Mpx scan's 320 MB.
pub fn read_small(path: &Path, longest_side: f64) -> Option<Encoded> {
    if let Some(part) = heif_part(path, Some(longest_side)) {
        return part;
    }
    let (image, icc, grey) = decoded(path, ALLOWED)?;
    let full = (image.width() as usize, image.height() as usize);
    let scale = (longest_side / full.0.max(full.1) as f64).min(1.0);
    let (w, h) = (((full.0 as f64 * scale).round() as u32).max(1), ((full.1 as f64 * scale).round() as u32).max(1));
    let small = match image {
        _ if scale >= 1.0 => image,
        DynamicImage::ImageRgb8(b) => DynamicImage::ImageRgb8(thumbnail(&b, w, h)),
        DynamicImage::ImageRgba8(b) => DynamicImage::ImageRgba8(thumbnail(&b, w, h)),
        DynamicImage::ImageLuma8(b) => DynamicImage::ImageLuma8(thumbnail(&b, w, h)),
        DynamicImage::ImageRgb16(b) => DynamicImage::ImageRgb16(thumbnail(&b, w, h)),
        DynamicImage::ImageRgba16(b) => DynamicImage::ImageRgba16(thumbnail(&b, w, h)),
        DynamicImage::ImageLuma16(b) => DynamicImage::ImageLuma16(thumbnail(&b, w, h)),
        other => DynamicImage::ImageRgba16(thumbnail(&other.to_rgba16(), w, h)),
    };
    Some(Encoded { full, ..Held::of((small, icc, grey)).encoded(None) })
}

/// The file decoded upright, its profile and whether it holds one grey channel, allocating at most `allowed` bytes.
fn decoded(path: &Path, allowed: u64) -> Option<(DynamicImage, Option<Vec<u8>>, bool)> {
    let cut = crate::share::cut_of(path);
    let path = cut.as_ref().map_or(path, |c| &c.scan);
    let file = std::fs::File::open(path).ok()?;
    let reading = crate::share::Reading::of(path, &file).ok()?;
    let mut reader = ImageReader::new(std::io::BufReader::new(reading.told(file)));
    if let Ok(named) = ImageFormat::from_path(path) {
        reader.set_format(named);
    }
    let mut reader = reader.with_guessed_format().ok()?;
    let mut limits = Limits::default();
    limits.max_alloc = Some(allowed);
    reader.limits(limits);
    let tiff = reader.format() == Some(ImageFormat::Tiff);
    // A TIFF's directory often lies past its pixels; the others are read from one end to the other, some as they open.
    if !tiff {
        reading.pixels();
    }
    let mut decoder = reader.into_decoder().ok()?;
    let mut icc = decoder.icc_profile().ok().flatten();
    if icc.is_none() && tiff {
        icc = tiff_profile(path);
    }
    let orientation = decoder.orientation().ok();
    let grey = !decoder.color_type().has_color();
    if tiff {
        reading.pixels();
    }
    let mut image = DynamicImage::from_decoder(decoder).ok()?;
    reading.past();
    if let Some(o) = orientation {
        image.apply_orientation(o);
    }
    if let Some(cut) = cut {
        let (x, y, w, h) = cut.frame.pixels((image.width() as usize, image.height() as usize));
        image = image.crop_imm(x as u32, y as u32, w as u32, h as u32);
    }
    Some((image, icc, grey))
}

/// The upright file's own size from its header, no sample read.
pub fn size(path: &Path) -> Option<(usize, usize)> {
    use image::metadata::Orientation;
    if let Some(cut) = oni_settings::cut::of(path) {
        return size(&cut.scan).map(|whole| crate::cut::size(&cut, whole));
    }
    if heif::claims(path) {
        return heif::size(path);
    }
    let mut decoder = ImageReader::open(path).ok()?.with_guessed_format().ok()?.into_decoder().ok()?;
    let (w, h) = decoder.dimensions();
    let turned = matches!(decoder.orientation().ok(), Some(Orientation::Rotate90 | Orientation::Rotate270 | Orientation::Rotate90FlipH | Orientation::Rotate270FlipH));
    Some(if turned { (h as usize, w as usize) } else { (w as usize, h as usize) })
}

/// A file no reader of ONI takes, named by its extension in capitals (`AVIF`); `None` when one takes
/// it, or when the file cannot be opened, which its absence tells instead.
pub(crate) fn unsupported(path: &Path) -> Option<String> {
    if heif::claims(path) {
        return None;
    }
    let reader = ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    if reader.format().is_some_and(|f| f.reading_enabled()) {
        return None;
    }
    let named = path.extension().map(|e| e.to_string_lossy().to_uppercase()).filter(|e| !e.is_empty());
    Some(named.or_else(|| reader.format().map(|f| format!("{f:?}").to_uppercase())).unwrap_or_default())
}

/// The reader's limits cap a TIFF tag at the pixels' own byte count, so a profile larger than a small
/// image's pixels (598 bytes over a 4 × 1 frame) is dropped; a decoder with the default limits reads it.
fn tiff_profile(path: &Path) -> Option<Vec<u8>> {
    let file = std::io::BufReader::new(std::fs::File::open(path).ok()?);
    TiffDecoder::new(file).ok()?.icc_profile().ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_png_reads_its_codes_and_a_reduction_keeps_the_side_asked() {
        let dir = std::env::temp_dir().join(format!("oni-plain-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("ramp.png");
        let image = image::RgbImage::from_fn(40, 20, |x, y| image::Rgb([(x * 6) as u8, 128, 255 - (x * 6 + y) as u8]));
        image.save(&path).unwrap();
        let full = read(&path, None).unwrap();
        assert_eq!((full.width, full.height), (40, 20));
        // Held, its rows read apart are the whole's; twin, each a row late.
        let held = held(&path).unwrap();
        let rows = |late: usize| {
            let mut out = vec![[0.0f32; 4]; 40 * 20];
            out.chunks_mut(40 * 7).enumerate().for_each(|(k, run)| held.frame.read((k * 7 + late).min(20 - run.len() / 40), run));
            out
        };
        assert!(rows(0) == full.pixels && rows(1) != full.pixels);
        assert!((full.pixels[0][1] - 128.0 / 255.0).abs() < 1e-6 && full.pixels[0][2] == 1.0, "{:?}", full.pixels[0]);
        assert!(!full.grey && full.icc.is_none());
        let small = read(&path, Some(10.0)).unwrap();
        assert_eq!((small.width, small.height, small.full), (10, 5, (40, 20)));
        // Twin: a side past the file's own size leaves it whole, never enlarged.
        assert_eq!(read(&path, Some(400.0)).unwrap().width, 40);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Two flat halves boxed to one pixel each: each the half's own code, the file's size kept as its full size.
    #[test]
    fn a_glance_boxes_the_file_on_its_own_samples_to_the_side_asked() {
        let dir = std::env::temp_dir().join(format!("oni-plain-glance-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("halves.png");
        image::RgbImage::from_fn(40, 20, |x, _| image::Rgb(if x < 20 { [10, 20, 30] } else { [200, 100, 50] })).save(&path).unwrap();
        let small = read_small(&path, 2.0).unwrap();
        assert_eq!((small.width, small.height, small.full), (2, 1, (40, 20)));
        let codes: Vec<[u8; 3]> = small.pixels.iter().map(|p| [0, 1, 2].map(|c| (p[c] * 255.0).round() as u8)).collect();
        assert_eq!(codes, [[10, 20, 30], [200, 100, 50]]);
        // Twin: a side past the file's own size leaves it whole, never enlarged.
        assert_eq!(read_small(&path, 400.0).unwrap().width, 40);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An uncompressed 16-bit RGB TIFF in one strip, as an editor may write a large scan.
    fn one_strip(path: &Path, w: u32, h: u32) {
        let data_len = w * h * 6;
        let (bits_at, ifd_at) = (8 + data_len, 8 + data_len + 6);
        let mut out = b"II*\0".to_vec();
        out.extend(ifd_at.to_le_bytes());
        out.extend((0..w * h * 3).flat_map(|i| ((i % 60_000) as u16).to_le_bytes()));
        out.extend([16, 0, 16, 0, 16, 0]);
        let entries: [(u16, u16, u32, u32); 8] = [(256, 4, 1, w), (257, 4, 1, h), (258, 3, 3, bits_at), (259, 3, 1, 1), (262, 3, 1, 2), (273, 4, 1, 8), (277, 3, 1, 3), (279, 4, 1, data_len)];
        out.extend((entries.len() as u16).to_le_bytes());
        for (tag, kind, count, value) in entries {
            out.extend(tag.to_le_bytes());
            out.extend(kind.to_le_bytes());
            out.extend(count.to_le_bytes());
            out.extend(if kind == 3 && count == 1 { u32::from(value as u16) } else { value }.to_le_bytes());
        }
        out.extend(0u32.to_le_bytes());
        std::fs::write(path, out).unwrap();
    }

    #[test]
    fn a_16_bit_tiff_in_one_strip_reads_past_the_readers_own_limit() {
        let dir = std::env::temp_dir().join(format!("oni-plain-strip-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("Scan.tif");
        one_strip(&path, 600, 400);
        let read = read(&path, Some(300.0)).expect("the scan reads");
        assert_eq!((read.width, read.height, read.full), (300, 200, (600, 400)));
        let glance = read_small(&path, 300.0).expect("and reads small");
        assert_eq!((glance.width, glance.height, glance.full), (300, 200, (600, 400)));
        // Twin: the same file under a limit as near its size as 512 MB is to a 45 Mpx scan is refused.
        assert!(read_within(&path, Some(300.0), 2_000_000).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_avif_is_named_unsupported_and_a_broken_tiff_is_left_to_its_decode() {
        let dir = std::env::temp_dir().join(format!("oni-plain-formats-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let avif = dir.join("IMG_0001.AVIF");
        std::fs::write(&avif, b"\0\0\0\x1cftypavif\0\0\0\0avifmif1miaf").unwrap();
        assert_eq!(unsupported(&avif).as_deref(), Some("AVIF"));
        // Twin: a HEIC's brands are Heifer's, so ONI reads it.
        let heic = dir.join("IMG_0001.HEIC");
        std::fs::write(&heic, b"\0\0\0\x18ftypheic\0\0\0\0mif1heic").unwrap();
        assert_eq!(unsupported(&heic), None);
        // Twin: a TIFF whose bytes are broken is a format ONI reads, so its failure is the decode's.
        let bad = dir.join("Bad.tif");
        std::fs::write(&bad, b"II*\0not a picture").unwrap();
        assert_eq!(unsupported(&bad), None);
        assert!(read(&bad, None).is_none(), "and it does fail to decode");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
