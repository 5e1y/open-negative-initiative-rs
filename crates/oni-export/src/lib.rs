//! Exported files of Open Negative Initiative: one writer for TIFF and JPEG, the metadata the hand
//! stated and nothing else, resize on one edge, the size estimate, the presets and the HDR gain map.

pub mod file;
pub mod gain_map;
pub mod ifd;
pub mod jpeg;
pub mod landing;
pub mod metadata;
pub mod presets;
pub mod resize;
pub mod settings;
pub mod tiff;

use std::fmt;
use std::path::{Path, PathBuf};

use oni_colour::{PaperCorrection, Quantised, Space};
use oni_i18n::tr;

pub use metadata::{ExifMetadata, Row, capture_date, scan_metadata};
pub use presets::Preset;
pub use resize::{Resize, resized};
pub use settings::{Format, Settings};

/// The copy a cell of the export column renders: large enough to judge the picture.
pub const PREVIEW_SIDE: f64 = 1600.0;

/// RGBA in floating point, rows top first: the rendered frame in the working space.
#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<f32>,
}

/// A frame in its output space, quantised for the file, with the profile it was converted into.
#[derive(Debug, Clone, PartialEq)]
pub struct Rendered {
    pub width: usize,
    pub height: usize,
    /// RGBA, alpha at full scale, or one grey a pixel.
    pub pixels: Quantised,
    /// Samples a pixel: 4, or 1 in greyscale.
    pub channels: usize,
    pub icc: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    Decode,
    Render,
    /// A stroke's patch could not be made, so the file would show its dust.
    Dust,
    /// A scratch could not be repaired along its path.
    Scratch,
    /// The disk's own reason, so the notice can say full, read-only or refused.
    Write(std::io::ErrorKind),
    Profile,
    WouldOverwriteOriginal,
    /// Past a JPEG's 65,535 pixels a side or its 16.7 MB profile.
    TooLargeForJpeg,
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Failure::Decode => tr("The RAW file could not be decoded."),
            Failure::Render => tr("Full-resolution rendering failed."),
            Failure::Dust => tr("A speck of dust could not be patched: the file is not written."),
            Failure::Scratch => tr("A scratch could not be repaired: the file is not written."),
            Failure::Profile => tr("The ICC profile chosen for the export can no longer be read."),
            Failure::Write(kind) => match kind {
                std::io::ErrorKind::StorageFull | std::io::ErrorKind::QuotaExceeded => {
                    tr("The disk is full: the file could not be written. A file already there is kept.")
                }
                std::io::ErrorKind::ReadOnlyFilesystem => tr("The disk is read-only: the file could not be written."),
                std::io::ErrorKind::PermissionDenied => tr("ONI is not allowed to write in that folder. A file already there is kept."),
                std::io::ErrorKind::NotFound => tr("The folder is no longer there: the file could not be written."),
                _ => tr("The file could not be written."),
            },
            Failure::TooLargeForJpeg => tr(
                "Too large for a JPEG, which holds at most 65,535 pixels a side and a 16.7 MB profile: choose TIFF or a smaller size.",
            ),
            Failure::WouldOverwriteOriginal => tr(
                "A file ONI did not export already has that name, an original perhaps: it is left as it was. Pick another folder or another name.",
            ),
        })
    }
}

impl std::error::Error for Failure {}

/// The file name a typed stem yields: one portable component that cannot manufacture a path, its
/// leading dots dropped and the original's name when empty, so no hidden file is written.
pub fn name(source: &Path, typed: &str, format: Format) -> String {
    let shown = |text: &str| oni_library::file_names::portable(text).trim_start_matches(|c| c == '.' || is_blank(c)).to_owned();
    let mut stem = shown(typed.trim_matches(is_blank));
    if stem.is_empty() {
        stem = shown(&self::stem(source));
    }
    if stem.is_empty() {
        stem = "export".into();
    }
    format!("{stem}.{}", format.file_extension())
}

/// The file a typed stem yields in `folder`, always directly inside it.
pub fn destination(folder: &Path, source: &Path, typed: &str, format: Format) -> PathBuf {
    let named = name(source, typed, format);
    oni_library::file_names::inside(folder, &named).unwrap_or_else(|| folder.join(format!("export.{}", format.file_extension())))
}

/// Foundation's `.whitespaces`: spaces and tabs, never a line break.
fn is_blank(c: char) -> bool {
    c.is_whitespace() && !matches!(c, '\n' | '\r' | '\u{0B}' | '\u{0C}' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

pub fn stem(source: &Path) -> String {
    source.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The one door from the working-space frame to the file's pixels: the space's matrix and curve, its
/// luminance on that curve in greyscale, or the profile's own conversion, quantised to the format's depth.
pub fn converted(image: &Image, export: &Settings) -> Result<Rendered, Failure> {
    let (grey, channels) = (export.greyscale, export.channels());
    let icc = icc(export).ok_or(Failure::Profile)?;
    let bits = export.format().bits();
    let (w, h) = (image.width, image.height);
    if w == 0 || h == 0 || image.pixels.len() != w * h * 4 {
        return Err(Failure::Render);
    }
    let pixels = match export.space() {
        // Never in greyscale: a printer's profile has no grey, refused with its icc above.
        Space::Profile(profile) => profile
            .converted(w, h, bits, |top, rows, out| {
                out.copy_from_slice(&image.pixels[top * w * 4..(top + rows) * w * 4])
            })
            .ok_or(Failure::Render)?,
        space => {
            let scale = if bits == 16 { 65535.0 } else { 255.0 };
            let encoded = |top: usize, rows: usize| {
                let band = &image.pixels[top * w * 4..(top + rows) * w * 4];
                let mut encoded = if grey { space.grey_encoded(band)? } else { space.encoded(band)? };
                // Premultiplied, as Core Image renders: a clear pixel, a contact sheet's gutter, writes black.
                for (p, s) in encoded.chunks_exact_mut(channels).zip(band.chunks_exact(4)) {
                    let a = s[3].clamp(0.0, 1.0);
                    p.iter_mut().for_each(|v| *v *= a);
                    if let Some(alpha) = p.get_mut(3) {
                        *alpha = a;
                    }
                }
                Some(encoded.into_iter().map(move |v| (v.clamp(0.0, 1.0) * scale).round()))
            };
            if bits == 16 {
                let mut out = vec![0u16; w * h * channels];
                oni_colour::legs::banded(h, w * channels, &mut out, oni_colour::legs::PIECE, true, |top, rows, o| {
                    o.iter_mut().zip(encoded(top, rows)?).for_each(|(o, v)| *o = v as u16);
                    Some(())
                })
                .ok_or(Failure::Render)?;
                Quantised::Sixteen(out)
            } else {
                let mut out = vec![0u8; w * h * channels];
                oni_colour::legs::banded(h, w * channels, &mut out, oni_colour::legs::PIECE, true, |top, rows, o| {
                    o.iter_mut().zip(encoded(top, rows)?).for_each(|(o, v)| *o = v as u8);
                    Some(())
                })
                .ok_or(Failure::Render)?;
                Quantised::Eight(out)
            }
        }
    };
    Ok(Rendered { width: w, height: h, pixels, channels, icc })
}

/// The profile the file embeds: its space's, or that space's grey.
fn icc(export: &Settings) -> Option<Vec<u8>> {
    if export.greyscale { export.space().grey_icc_data() } else { export.space().icc_data() }
}

/// One function for the written file and the estimate, so the estimate weighs what the file carries.
pub fn encoded(rendered: &Rendered, export: &Settings, metadata: &ExifMetadata) -> Option<Vec<u8>> {
    let (primary, exif) = metadata::stated(metadata);
    match export.format() {
        Format::Tiff16 => tiff::encoded(rendered, export.compress_tiff, &primary, &exif),
        Format::Jpeg => {
            let base = jpeg::encoded(rendered, export.jpeg_quality, &primary, &exif)?;
            if export.writes_gain_map() { gain_map::file(&base, rendered.width, rendered.height) } else { Some(base) }
        }
    }
}

/// Where one frame lands: a new file, or an earlier export the ledger vouches for when `replacing`.
pub struct Landing<'a> {
    pub path: &'a Path,
    pub ledger: &'a mut file::Ledger,
    pub replacing: bool,
}

/// Writes one frame through a temporary file and a rename. Refuses its own source and any file ONI
/// did not export before `render` runs, and again at the rename; `render` yields the full frame.
pub fn write(
    source: &Path,
    to: Landing<'_>,
    render: impl FnOnce() -> Result<Image, Failure>,
    paper: &PaperCorrection,
    export: &Settings,
    metadata: &ExifMetadata,
) -> Result<(), Failure> {
    lands(source, to.path, to.ledger, to.replacing)?;
    let bytes = file_bytes(render()?, paper, export, metadata)?;
    land(to, &bytes)
}

/// Whether a frame of `source` may land at `destination`: never on its source, nor on a file ONI did
/// not export, nor on an earlier export unless `replacing`.
pub fn lands(source: &Path, destination: &Path, ledger: &file::Ledger, replacing: bool) -> Result<(), Failure> {
    let lands = match file::standing(destination, ledger) {
        file::Standing::Free => true,
        file::Standing::Export => replacing,
        file::Standing::Original => false,
    };
    if !lands || file::canonical(destination) == file::canonical(source) {
        return Err(Failure::WouldOverwriteOriginal);
    }
    Ok(())
}

/// The file's bytes from the full frame: resized, its paper laid, converted, then encoded with its
/// line's metadata, its date included: a cleared one writes none.
pub fn file_bytes(full: Image, paper: &PaperCorrection, export: &Settings, metadata: &ExifMetadata) -> Result<Vec<u8>, Failure> {
    let scale = export.resize.scale(full.width as f64, full.height as f64);
    let mut out = resized(full, scale);
    let icc = icc(export).map_or(0, |icc| icc.len());
    if export.format() == Format::Jpeg && !jpeg::fits(out.width, out.height, icc) {
        return Err(Failure::TooLargeForJpeg);
    }
    oni_colour::paper::laid(paper, &mut out.pixels, export.space());
    let rendered = converted(&out, export)?;
    drop(out);
    encoded(&rendered, export, metadata).ok_or(Failure::Write(std::io::ErrorKind::InvalidData))
}

/// The bytes written at the landing, which the ledger then vouches for.
pub fn land(to: Landing<'_>, bytes: &[u8]) -> Result<(), Failure> {
    match file::put(to.path, bytes, to.ledger, to.replacing) {
        Ok(()) => {
            let _ = to.ledger.note(to.path);
            Ok(())
        }
        Err(file::Refused::Taken) => Err(Failure::WouldOverwriteOriginal),
        Err(file::Refused::Io(e)) => Err(Failure::Write(e.kind())),
    }
}

/// Estimated weight of a file of `full_pixels`, extrapolated from `preview` by ratio of areas: more
/// accurate than a full-resolution crop, which lands on one particular area.
pub fn estimate(preview: &Image, full_pixels: f64, export: &Settings) -> u64 {
    let preview_pixels = (preview.width * preview.height) as f64;
    if preview_pixels <= 0.0 {
        return 0;
    }
    // Uncompressed, the weight is exact: each channel 16 bits.
    if export.format() == Format::Tiff16 && !export.compress_tiff {
        return full_pixels as u64 * 2 * export.channels() as u64;
    }
    let Ok(rendered) = converted(preview, export) else { return 0 };
    let Some(data) = encoded(&rendered, export, &ExifMetadata::default()) else { return 0 };
    (data.len() as f64 * (full_pixels / preview_pixels)) as u64
}
