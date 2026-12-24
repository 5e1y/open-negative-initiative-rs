//! Decoding a frame: the RAW engine, a linear scan, a plain file, RGB passes laid as one, and the reduced preview.

use super::*;
use crate::decode_gate::{Wanted, placed};
use oni_i18n::tr;

/// The editor's RAWs decoded whole as they open (the Settings' choice); off, at LibRaw's half size.
pub static FULL_DECODE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The long side every editor render and thumbnail starts from.
pub const PREVIEW_SIDE: usize = 2000;

/// Scene-linear Rec. 2020, row-major, alpha 1.
#[derive(Clone)]
pub struct Linear {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<[f32; 4]>,
}

/// A file read on the CPU: the whole frame, or a linear scan already reduced while reading.
pub struct Decoded {
    pub linear: Linear,
    /// The frame's full-resolution width, which the dosed radii and the crop are measured on.
    pub full_width: f64,
    /// `Some(grey)` for a file naming no profile, which the hand may say how to read.
    pub undeclared: Option<bool>,
    /// The photo's grain arrangement, read off its file: the same at every size it decodes at.
    pub seed: [u32; 2],
}

/// The grain seed of the photo at `path`; `[0, 0]`, the lattice as it is, for a file whose print is unread.
fn seed(path: &Path) -> [u32; 2] {
    oni_settings::sidecar::identity::seed(path).unwrap_or_default()
}

pub use oni_settings::Reading;

/// The reading `path`'s sidecar asks for, a new photo's its roll's: what its opening decodes under, so a decode ahead
/// is the one its opening reads back.
pub(crate) fn sidecar_reading(path: &Path) -> Reading {
    let mosaic = oni_decode::decodes_via_mosaic(path);
    oni_settings::sidecar::read(path, mosaic).map(|l| Reading::of(&l.settings)).unwrap_or_default()
}

/// `RawDecode.linear` on its preview: a lead's three passes composed, any other file alone.
pub fn decode(path: &Path, reading: Reading) -> Result<Decoded, String> {
    match reading.passes.clone() {
        Some(passes) => composed(path, &passes, |p| alone(p, reading.clone())),
        None => alone(path, reading),
    }
}

/// `RawDecode.alone` on its preview: the branch the bytes claim, the preview side asked of it; a RAW
/// at LibRaw's half size, or whole when the Settings ask it, so the full resolution costs no second decode.
pub fn alone(path: &Path, reading: Reading) -> Result<Decoded, String> {
    match oni_decode::route(path) {
        oni_decode::Branch::Mosaic => mosaic(path, opening_side(), &reading, &|| {}),
        oni_decode::Branch::LinearRgb => {
            let (full, _) = oni_decode::container::pixel_size(path).ok_or(tr("its container is unreadable"))?;
            linear_scan(path, Some(PREVIEW_SIDE as f64), reading, full)
        }
        oni_decode::Branch::Plain => plain(path, Some(PREVIEW_SIDE as f64), reading),
    }
}

/// The side an opening decodes a RAW at: whole when the Settings ask it, else LibRaw's half size.
pub(super) fn opening_side() -> usize {
    if FULL_DECODE.load(std::sync::atomic::Ordering::Relaxed) { 0 } else { oni_decode::HALF }
}

/// `decode`'s RAWs kept on disk for their opening to read back, nothing turned into floats; a file that fails is said
/// by its opening.
pub fn keep(path: &Path, reading: &Reading) {
    let one = |p: &Path| {
        if oni_decode::route(p) != oni_decode::Branch::Mosaic {
            return;
        }
        // The place before the decode's flight, as `mosaic` takes them: a hand holding a place may wait on that flight.
        let wanted = Wanted { path: p.to_path_buf(), kept: true, read_back: false };
        let _ = placed(&wanted, || oni_decode::keep(p, 1.0, opening_side(), neutral(reading)));
    };
    match &reading.passes {
        Some(passes) => [&passes.green, &passes.red, &passes.blue].into_iter().for_each(|n| one(&beside(path, n))),
        None => one(path),
    }
}

/// Whether opening the RAW at `path` decodes nothing: its decode is kept, or it is none and is read as it is.
pub fn is_kept(path: &Path, reading: &Reading) -> bool {
    oni_decode::route(path) != oni_decode::Branch::Mosaic || oni_decode::is_kept(path, 1.0, opening_side(), neutral(reading))
}

/// `decode` for a copy no longer than `side`: a RAW is read at half size when its sensor is twice as
/// long, which skips the demosaic; the measuring copies and the roll's previews never need more.
pub fn decode_for(path: &Path, reading: Reading, side: usize) -> Result<Decoded, String> {
    let one = |p: &Path, r: Reading| match oni_decode::route(p) {
        oni_decode::Branch::Mosaic => mosaic(p, side, &r, &|| {}),
        _ => alone(p, r),
    };
    match reading.passes.clone() {
        Some(passes) => composed(path, &passes, |p| one(p, reading.clone())),
        None => one(path, reading),
    }
}

/// The frame's own pixels, unreduced: what a zoom past the preview reads.
pub fn decode_full(path: &Path, reading: Reading) -> Result<Decoded, String> {
    decode_full_heard(path, reading, &|| {})
}

/// `decode_full`, telling `demosaicing` as a mosaic, read, starts being demosaiced: once for each pass of a frame of three.
pub fn decode_full_heard(path: &Path, reading: Reading, demosaicing: &dyn Fn()) -> Result<Decoded, String> {
    let one = |p: &Path, r: Reading| match oni_decode::route(p) {
        oni_decode::Branch::LinearRgb => linear_scan(p, None, r, 0),
        oni_decode::Branch::Plain => plain(p, None, r),
        oni_decode::Branch::Mosaic => mosaic(p, 0, &r, demosaicing),
    };
    match reading.passes.clone() {
        Some(passes) => composed(path, &passes, |p| one(p, reading.clone())),
        None => one(path, reading),
    }
}

/// A place among the decodes; a thread whose work was superseded meanwhile gets an empty error, said nowhere.
fn place() -> Result<crate::decode_gate::Slot<'static>, String> {
    crate::decode_gate::slot().ok_or_else(String::new)
}

/// What a RAW whose file ends before its pixels do says, as a copy interrupted or still running leaves it.
pub fn cut_short() -> String {
    tr("the file ends before its picture does: an interrupted copy? Copy it again from its source.").into()
}

/// A RAW through LibRaw, at half size when `side` (0: whole) fits in half the sensor, in its camera's own channels where
/// `reading` asks it.
fn mosaic(path: &Path, side: usize, reading: &Reading, demosaicing: &dyn Fn()) -> Result<Decoded, String> {
    let kept = side <= oni_decode::HALF;
    let read_back = oni_decode::is_kept(path, 1.0, side.min(oni_decode::HALF), neutral(reading));
    let wanted = Wanted { path: path.to_path_buf(), kept, read_back };
    let read = || oni_decode::decode_with(path, 1.0, side, neutral(reading), !reading.camera_channels, demosaicing);
    // Superseded while it waited for its place: said nowhere.
    let (d, factor) = placed(&wanted, read).ok_or_else(String::new)?.map_err(|e| match e {
        e if e.is_cut_short() => cut_short(),
        // Called off as its frame was left: said nowhere, as a decode superseded in its queue is.
        e if e.is_abandoned() => String::new(),
        e if e.is_nikon_he() => tr("it is Nikon’s High Efficiency RAW (HE or HE*), which ONI reads as a DNG: convert it, or set the camera to Lossless compressed RAW").into(),
        e if e.is_jpeg_xl() => tr("it is a DNG packed as JPEG XL, which ONI does not read: set the phone’s RAW to JPEG lossless, its most compatible format").into(),
        e => tr!("LibRaw cannot decode it (code {code})", code = e.0),
    })?;
    let full_width = (d.width * factor) as f64;
    Ok(Decoded { linear: Linear { width: d.width, height: d.height, pixels: d.pixels }, full_width, undeclared: None, seed: seed(path) })
}

/// The light a RAW is balanced on: a slide's own, else a negative's.
fn neutral(reading: &Reading) -> oni_decode::Neutral {
    if reading.slide { oni_decode::Neutral::Slide } else { oni_decode::Neutral::Negative }
}

/// One file, never its passes, no longer than `side` (`None`: whole).
pub(crate) fn decode_alone(path: &Path, side: Option<f64>) -> Result<Decoded, String> {
    let reading = Reading::default();
    let mut d = match oni_decode::route(path) {
        oni_decode::Branch::Mosaic => mosaic(path, side.map_or(0, |s| s.ceil() as usize), &reading, &|| {})?,
        oni_decode::Branch::LinearRgb => {
            let (full, _) = oni_decode::container::pixel_size(path).ok_or(tr("its container is unreadable"))?;
            linear_scan(path, side, reading, full)?
        }
        oni_decode::Branch::Plain => plain(path, side, reading)?,
    };
    if let Some(side) = side {
        d.linear = shrunk(&d.linear, side);
    }
    Ok(d)
}

/// The image averaged down to `side` on its long side, each pixel the mean of the source pixels
/// whose centres it covers; a smaller one is kept.
pub fn shrunk(l: &Linear, side: f64) -> Linear {
    let long = l.width.max(l.height) as f64;
    if long <= side || l.width == 0 || l.height == 0 {
        return l.clone();
    }
    let scale = side / long;
    let (w, h) = (((l.width as f64 * scale).round() as usize).max(1), ((l.height as f64 * scale).round() as usize).max(1));
    let span = |i: usize, n: usize, of: usize| {
        let (a, b) = (i * of / n, ((i + 1) * of / n).max(i * of / n + 1));
        a..b.min(of)
    };
    let mut pixels = vec![[0.0f32; 4]; w * h];
    let line = |row: usize, out: &mut [[f32; 4]]| {
        let rows = span(row, h, l.height);
        for (col, out) in out.iter_mut().enumerate() {
            let cols = span(col, w, l.width);
            let mut sum = [0.0f64; 4];
            for y in rows.clone() {
                for x in cols.clone() {
                    let p = l.pixels[y * l.width + x];
                    for c in 0..4 {
                        sum[c] += f64::from(p[c]);
                    }
                }
            }
            let n = (rows.len() * cols.len()).max(1) as f64;
            *out = sum.map(|v| (v / n) as f32);
        }
    };
    let band = h.div_ceil(std::thread::available_parallelism().map_or(1, |n| n.get()));
    std::thread::scope(|scope| {
        for (i, rows) in pixels.chunks_mut(band * w).enumerate() {
            let line = &line;
            scope.spawn(move || rows.chunks_mut(w).enumerate().for_each(|(r, out)| line(i * band + r, out)));
        }
    });
    Linear { width: w, height: h, pixels }
}

/// Red from the red pass, green from the green, blue from the blue, on the
/// green pass's extent, the red and blue laid by their registration; a missing pass fails the frame.
pub fn composed(lead: &Path, passes: &oni_settings::frame::RgbPasses, decode: impl Fn(&Path) -> Result<Decoded, String>) -> Result<Decoded, String> {
    let beside = |name: &str| beside(lead, name);
    // A pass gone is named, never left to a decoder that would only say it cannot read it.
    let missing = [&passes.red, &passes.green, &passes.blue].map(|n| !beside(n).exists());
    match missing {
        [true, ..] => return Err(tr!("Its red pass “{pass}” is missing beside it.", pass = passes.red)),
        [_, true, _] => return Err(tr!("Its green pass “{pass}” is missing beside it.", pass = passes.green)),
        [.., true] => return Err(tr!("Its blue pass “{pass}” is missing beside it.", pass = passes.blue)),
        _ => {}
    }
    let green = decode(&beside(&passes.green)).map_err(|e| tr!("its green pass: {error}", error = e))?;
    let red = decode(&beside(&passes.red)).map_err(|e| tr!("its red pass: {error}", error = e))?;
    let blue = decode(&beside(&passes.blue)).map_err(|e| tr!("its blue pass: {error}", error = e))?;
    let fits = passes.registration.unwrap_or_default();
    let (w, h) = (green.linear.width, green.linear.height);
    let r = laid(&red.linear, &fits.red, w, h, 0);
    let b = laid(&blue.linear, &fits.blue, w, h, 2);
    let pixels = green.linear.pixels.iter().enumerate().map(|(i, g)| [r[i], g[1], b[i], 1.0]).collect();
    Ok(Decoded { linear: Linear { width: w, height: h, pixels }, full_width: green.full_width, undeclared: None, seed: seed(lead) })
}

/// The pass `name` in its lead's folder.
fn beside(lead: &Path, name: &str) -> PathBuf {
    lead.parent().map_or_else(|| PathBuf::from(name), |f| f.join(name))
}

/// One channel of a pass on a `w` × `h` frame through its fit, sampled bilinearly with the pass's
/// edge held past it, as `clampedToExtent().transformed(by:)` reads it; y up as Core Image counts.
pub fn laid(pass: &Linear, fit: &oni_settings::frame::Fit, w: usize, h: usize, channel: usize) -> Vec<f32> {
    let identity = *fit == oni_settings::frame::Fit::default();
    if identity && (pass.width, pass.height) == (w, h) {
        return pass.pixels.iter().map(|p| p[channel]).collect();
    }
    let (fw, fh) = (w as f64, h as f64);
    let (mx, my) = (fw / 2.0, fh / 2.0);
    let (cs, sn) = (fit.rotation.cos() * fit.scale, fit.rotation.sin() * fit.scale);
    let (a, b, c, d) = (cs, sn, -sn, cs);
    let tx = mx - (a * mx + c * my) + fit.dx * fw;
    let ty = my - (b * mx + d * my) + fit.dy * fw;
    let det = a * d - b * c;
    let texel = |x: i64, y_up: i64| -> f32 {
        let col = x.clamp(0, pass.width as i64 - 1) as usize;
        let row = (pass.height as i64 - 1 - y_up).clamp(0, pass.height as i64 - 1) as usize;
        pass.pixels[row * pass.width + col][channel]
    };
    let mut out = Vec::with_capacity(w * h);
    for row in 0..h {
        let oy = fh - row as f64 - 0.5;
        for col in 0..w {
            let (px, py) = (col as f64 + 0.5 - tx, oy - ty);
            // The fit's inverse: where in the pass this output point was taken from.
            let (ix, iy) = ((d * px - c * py) / det - 0.5, (-b * px + a * py) / det - 0.5);
            let (x0, y0) = (ix.floor(), iy.floor());
            let (fx, fy) = ((ix - x0) as f32, (iy - y0) as f32);
            let (x0, y0) = (x0 as i64, y0 as i64);
            let top = texel(x0, y0) * (1.0 - fx) + texel(x0 + 1, y0) * fx;
            let up = texel(x0, y0 + 1) * (1.0 - fx) + texel(x0 + 1, y0 + 1) * fx;
            out.push(top * (1.0 - fy) + up * fy);
        }
    }
    out
}

/// The container's own channels, or converted from its ColorMatrix1 when the windows were measured
/// so; a file naming no matrix is in the working space already. `full` 0 reads the decode's width.
pub(crate) fn linear_scan(path: &Path, side: Option<f64>, reading: Reading, full: usize) -> Result<Decoded, String> {
    let _slot = place()?;
    scanned(path, side, reading, full)
}

/// `linear_scan` outside the decodes' places.
fn scanned(path: &Path, side: Option<f64>, reading: Reading, full: usize) -> Result<Decoded, String> {
    let mut d = oni_decode::container::linear(path, side).ok_or(tr("its samples are unreadable"))?;
    if reading.primaries_converted {
        let (matrix, illuminant) = oni_decode::container::calibration(path).ok_or(tr("its container is unreadable"))?;
        if let Some(m) = oni_colour::source::calibrated_to_working(&matrix, illuminant) {
            for p in &mut d.pixels {
                let v = oni_colour::pcs::mul_f32(&m, [p[0], p[1], p[2]]);
                p[..3].copy_from_slice(&v);
            }
        }
    }
    let full_width = if full > 0 { full } else { d.width } as f64;
    Ok(Decoded { linear: Linear { width: d.width, height: d.height, pixels: d.pixels }, full_width, undeclared: None, seed: seed(path) })
}

/// `plainLinear`: the file's curve undone in its profile, else the chosen encoding, else sRGB.
pub fn plain(path: &Path, side: Option<f64>, reading: Reading) -> Result<Decoded, String> {
    let _slot = place()?;
    let e = oni_decode::plain::read(path, side).ok_or(tr("no image reader takes it"))?;
    Ok(linearised(path, e, &reading))
}

/// A file other than a RAW read no longer than `side`, outside the decodes' places so the canvas shows it while they run:
/// its bare channels, or the colours it shows where `converted`; none for a RAW, whose glance is its JPEG.
pub(crate) fn glance(path: &Path, side: f64, converted: bool) -> Option<Decoded> {
    let reading = Reading { primaries_converted: converted, ..Reading::default() };
    match oni_decode::route(path) {
        oni_decode::Branch::Mosaic => None,
        oni_decode::Branch::LinearRgb => scanned(path, Some(side), reading, oni_decode::container::pixel_size(path)?.0).ok(),
        oni_decode::Branch::Plain => Some(linearised(path, oni_decode::plain::read_small(path, side)?, &reading)),
    }
}

/// A plain file's codes undone in its profile, else the encoding `reading` chooses, else sRGB.
fn linearised(path: &Path, mut e: oni_decode::plain::Encoded, reading: &Reading) -> Decoded {
    if e.gain_map {
        crate::timing::line(&format!("{}: its HDR gain map left aside, its SDR picture read", crate::anonymity::token(&path.to_string_lossy())));
    }
    oni_colour::source::Source::of(e.icc.as_deref(), reading.source_encoding, e.grey).linearise(&mut e.pixels, !reading.primaries_converted);
    let undeclared = e.icc.is_none().then_some(e.grey);
    Decoded { linear: Linear { width: e.width, height: e.height, pixels: e.pixels }, full_width: e.full.0 as f64, undeclared, seed: seed(path) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oni_settings::PipelineSettings;
    #[test]
    fn a_slide_reads_its_raw_at_its_own_balance_so_a_film_change_decodes_again() {
        let read = |m| Reading::of(&PipelineSettings::rest(m, true));
        let (slide, negative) = (read(oni_settings::ConversionMode::Positive), read(oni_settings::ConversionMode::Negative));
        assert!(slide.slide && slide != negative, "the open frame's reading moves, which decodes it again");
        assert!(!negative.slide && !read(oni_settings::ConversionMode::Monochrome).slide, "twin: B&W reads a negative's RAW");
    }

    #[test]
    fn a_decode_ahead_reads_a_slide_as_its_opening_does() {
        let dir = std::env::temp_dir().join(format!("oni-sidecar-reading-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let slide = dir.join("slide.RW2");
        std::fs::write(&slide, b"").unwrap();
        let settings = PipelineSettings::rest(oni_settings::ConversionMode::Positive, true);
        oni_settings::sidecar::write(&settings, &slide, Default::default()).unwrap();
        let read = sidecar_reading(&slide);
        assert_eq!(read, Reading::of(&settings), "the reading its opening decodes under");
        // Twin: the rest's reading, which a decode ahead once took, is another decode of a slide.
        assert_ne!(read, Reading::default());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
