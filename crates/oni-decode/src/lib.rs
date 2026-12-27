//! RAW decoding through LibRaw, pinned: demosaiced once, then turned into scene-linear Rec. 2020 in floating point.
//! `route` sorts a file onto its branch from its bytes; `container` reads a linear scan's TIFF.

pub mod camera;
pub mod container;
pub mod embedded;
pub mod plain;
pub mod cache;
mod abandon;
pub use abandon::{Abandon, watched_by, watching};
mod heads;
mod heif;
mod linear;
mod source;
mod neutral;
mod m3;
mod cut;
mod frame;
pub use frame::Frame;
mod size;
mod share;
pub use share::share;
#[cfg(test)]
mod stamp;
mod ffi;
mod balance;
mod branch;
mod mosaic;
// Links LibRaw's archive; that crate holds no Rust to name.
use oni_libraw as _;
pub use size::full_size;
pub use cut::under;
pub use neutral::Neutral;

pub(crate) use balance::NEUTRAL_UV;
use balance::{baseline, conversion};
#[cfg(test)]
use balance::{Conversion, converted_on, D65_XY, bradford, rec2020_from_xyz, white_xyz, xyz};
#[cfg(test)]
use m3::apply;
pub use branch::{Branch, decodes_via_mosaic, is_low_precision, is_raw, route, unsupported_on};
use ffi::{Session, oni_inset, oni_mosaic, oni_open, oni_process};
pub use mosaic::{Mosaic, is_nikon_he, mosaic, reads};

use source::{Route, Source};
use std::os::raw::{c_int, c_ushort};
use linear::Turned;
use std::path::Path;
use std::sync::Arc;

type M3 = [[f64; 3]; 3];

pub use oni_settings::white::DEFAULT_BASELINE_EV;

pub struct Linear {
    pub width: usize,
    pub height: usize,
    /// Row-major RGBA, scene-linear Rec. 2020, alpha 1; unclamped above 1.
    pub pixels: Vec<[f32; 4]>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct DecodeError(pub i32);

/// Neither a monochrome sensor nor one of three colours with a matrix, the table's or its file's own, so no balance can
/// be derived.
pub(crate) const NO_COLOUR_MATRIX: i32 = -4;
/// The file ends before its pixels do: a copy interrupted or still running.
pub(crate) const CUT_SHORT: i32 = -5;
/// Nikon's High Efficiency RAW (HE, HE*), which ONI reads through a DNG of it.
pub(crate) const NIKON_HE: i32 = -6;
/// A DNG whose picture is packed as JPEG XL, as recent phones write theirs, which LibRaw cannot unpack.
pub(crate) const JPEG_XL: i32 = -7;
/// The decode was called off by its `Abandon` (LibRaw's `LIBRAW_CANCELLED_BY_CALLBACK`).
pub(crate) const ABANDONED: i32 = -100_010;

impl DecodeError {
    pub fn is_cut_short(&self) -> bool {
        self.0 == CUT_SHORT
    }

    pub fn is_nikon_he(&self) -> bool {
        self.0 == NIKON_HE
    }

    pub fn is_jpeg_xl(&self) -> bool {
        self.0 == JPEG_XL
    }

    pub fn is_abandoned(&self) -> bool {
        self.0 == ABANDONED
    }
}

/// Decodes `path`; `exposure_gain` is LibRaw's linear exposure shift, 1 for none. Safe from several
/// threads at once: every decode owns its LibRaw instance.
pub fn decode(path: &Path, exposure_gain: f32) -> Result<Linear, DecodeError> {
    decode_for(path, exposure_gain, 0).map(|(linear, _)| linear)
}

/// The `side` that reads any sensor at LibRaw's half size, kept on disk as a whole decode is.
pub const HALF: usize = 1;

/// `decode` for a copy no longer than `side`: a mosaic twice as long is read at half size, a sensor
/// pixel per 2x2 block with no demosaic; the factor back to the full frame beside it.
pub fn decode_for(path: &Path, exposure_gain: f32, side: usize) -> Result<(Linear, usize), DecodeError> {
    decode_on(path, exposure_gain, side, Neutral::Negative)
}

/// `decode_for` balanced on `neutral`.
pub fn decode_on(path: &Path, exposure_gain: f32, side: usize, neutral: Neutral) -> Result<(Linear, usize), DecodeError> {
    decode_with(path, exposure_gain, side, neutral, true, &|| {})
}

/// `decode_on` in the camera's own channels balanced at `neutral` where `matrix` is off. `demosaicing` is told as a mosaic
/// read is about to be demosaiced: never for a decode kept on disk, a half-size one or a file with no mosaic.
pub fn decode_with(path: &Path, exposure_gain: f32, side: usize, neutral: Neutral, matrix: bool, demosaicing: &dyn Fn()) -> Result<(Linear, usize), DecodeError> {
    decode_held(path, exposure_gain, side, neutral, matrix, demosaicing).map(|(frame, factor)| (frame.whole(), factor))
}

/// `decode_with`, its samples left as LibRaw gives them until their rows are read.
pub fn decode_held(path: &Path, exposure_gain: f32, side: usize, neutral: Neutral, matrix: bool, demosaicing: &dyn Fn()) -> Result<(Frame, usize), DecodeError> {
    decoded_by(path, exposure_gain, side, neutral, Route::WHOLE, matrix, demosaicing)
}

/// The camera's own channels in place of `matrix`'s conversion: each balanced as `matrix` balances its neutral, its row
/// sums, all one, so the white still reads (1, 1, 1) times the baseline's gain.
fn unconverted(matrix: &[[f32; 3]; 3]) -> [[f32; 3]; 3] {
    let gain = matrix.iter().map(|r| r.iter().sum::<f32>()).sum::<f32>() / 3.0;
    [[gain, 0.0, 0.0], [0.0, gain, 0.0], [0.0, 0.0, gain]]
}

/// The matrix that carries `path`'s own channels, each balanced at `neutral`, into the working space: a neutral stays as it
/// is through it. Reads the file's header, never its pixels.
pub fn colour_matrix(path: &Path, neutral: Neutral) -> Result<[[f64; 3]; 3], DecodeError> {
    let path = &*oni_settings::cut::source(path);
    let mut source = Source::open(path, Route::PLATFORM)?;
    let mut s = Session(unsafe { std::mem::zeroed() });
    let rc = unsafe { oni_open(source.name(), source.take(), 1.0, 0, &mut s.0) };
    if rc != 0 {
        return Err(DecodeError(rc));
    }
    let cam_xyz: M3 = [0, 1, 2].map(|r| s.0.cam_xyz[r].map(f64::from));
    let conv = conversion(s.0.colors, &cam_xyz, 0.0, neutral).ok_or(DecodeError(NO_COLOUR_MATRIX))?;
    Ok(conv.matrix.map(|row| {
        let sum: f64 = row.iter().map(|v| f64::from(*v)).sum();
        row.map(|v| f64::from(v) / sum)
    }))
}

/// The keys `path`'s decode is kept under: its own for a whole or a `HALF` decode, else the `HALF` one that serves it.
fn keys(path: &Path, exposure_gain: f32, side: usize, neutral: Neutral) -> (Option<String>, Option<String>) {
    // Its key keeps the word `Matrix`, so the decodes already kept stay valid.
    let slide = if neutral == Neutral::Slide { "|slide" } else { "" };
    let keyed = |side: usize| cache::key(path, &format!("{:08x}|Matrix|{side}{slide}", exposure_gain.to_bits()));
    let key = (side == 0 || side == HALF).then(|| keyed(side)).flatten();
    // A shorter copy LibRaw reads at half size is the `HALF` decode pixel for pixel: one kept serves it.
    let half = (side > HALF).then(|| keyed(HALF)).flatten();
    (key, half)
}

/// Stops a decode before it starts when its thread's work was called off.
fn called_off() -> Result<(), DecodeError> {
    match abandon::watching() {
        Some(watch) if watch.abandoned() => Err(DecodeError(ABANDONED)),
        _ => Ok(()),
    }
}

/// LibRaw's image in its own buffer, three samples a pixel, the window of it handed out, and how it is turned and converted.
struct Developed {
    session: Session,
    stride: usize,
    at: (usize, usize, usize, usize),
    matrix: [[f32; 3]; 3],
    ceiling: [f32; 3],
    factor: usize,
}

impl Developed {
    fn samples(&self) -> &[c_ushort] {
        let d = &self.session.0;
        // SAFETY: LibRaw's image holds these samples until the session that owns it is dropped.
        unsafe { std::slice::from_raw_parts(d.pixels, self.stride * d.height as usize * 3) }
    }

    /// The window written to disk under `key`.
    fn kept(&self, key: &str) {
        let (raw, w, (x, y, width, height)) = (self.samples(), self.stride, self.at);
        let head = cache::Kept { width, height, flip: self.session.0.flip, factor: self.factor, matrix: self.matrix, ceiling: self.ceiling, raw: Vec::new() };
        cache::write(key, &head, (y..y + height).map(|row| &raw[(row * w + x) * 3..(row * w + x + width) * 3]));
    }
}

fn decoded_by(path: &Path, exposure_gain: f32, side: usize, neutral: Neutral, route: Route, converted: bool, demosaicing: &dyn Fn()) -> Result<(Frame, usize), DecodeError> {
    // A picture cut from a scan reads its scan's decode, one for them all, and turns its own part of it into floats.
    let cut = share::cut_of(path);
    let side = cut.as_ref().map_or(side, |c| cut::sided(c, side));
    let path = cut.as_ref().map_or(path, |c| &c.scan);
    let part = |at: (usize, usize, usize, usize), flip: i32| cut.as_ref().map_or(at, |c| cut::under(&c.frame, at, flip));
    let laid = |m: [[f32; 3]; 3]| if converted { m } else { unconverted(&m) };
    // A film's own channels keep what the sensor holds: the light round a negative is no light of its picture.
    let topped = |ceiling: [f32; 3]| converted.then_some(ceiling);
    // A whole or a `HALF` decode is kept on disk, and one kept is read back in place of LibRaw's.
    let (key, half) = keys(path, exposure_gain, side, neutral);
    called_off()?;
    // The same decode running on another thread, a photo's ahead of its opening, is waited for and read back; a shorter
    // copy, which keeps nothing, waits for the `HALF` one under way that serves it.
    let flight = key.as_deref().map(cache::Flight::take);
    if let Some(half) = half.as_deref() {
        drop(cache::Flight::landed(half));
    }
    let kept = key.as_deref().and_then(cache::read).or_else(|| half.as_deref().and_then(cache::read).filter(|k| k.factor == 2 && k.width.max(k.height) >= side));
    if let Some(k) = kept {
        let window = part((0, 0, k.width, k.height), k.flip);
        let turned = Turned { stride: k.width, window, flip: k.flip, matrix: laid(k.matrix), ceiling: topped(k.ceiling) };
        let (width, height) = turned.sides();
        return Ok((Frame::new(width, height, move |from, out| turned.read(&k.raw, from, out)), k.factor));
    }
    let made = Arc::new(developed(path, exposure_gain, side, neutral, route, demosaicing)?);
    let (flip, factor) = (made.session.0.flip, made.factor);
    let turned = Turned { stride: made.stride, window: part(made.at, flip), flip, matrix: laid(made.matrix), ceiling: topped(made.ceiling) };
    let (width, height) = turned.sides();
    // Written behind the caller, whose picture waits on no disk; its flight lasts until it is, so another asking reads it.
    if let Some(key) = key {
        let made = made.clone();
        let _ = std::thread::Builder::new().name("decode-kept".into()).spawn(move || {
            let _flight = flight;
            made.kept(&key);
        });
    }
    Ok((Frame::new(width, height, move |from, out| turned.read(made.samples(), from, out)), factor))
}

/// `decode_with`'s decode kept on disk for its opening to read back, nothing turned into floats; one kept already is only
/// dated as used. With no key to keep it under, a side neither whole nor `HALF` or a file unread, nothing is made.
pub fn keep(path: &Path, exposure_gain: f32, side: usize, neutral: Neutral) -> Result<(), DecodeError> {
    let cut = share::cut_of(path);
    let side = cut.as_ref().map_or(side, |c| cut::sided(c, side));
    let path = cut.as_ref().map_or(path, |c| &c.scan);
    let (Some(key), _) = keys(path, exposure_gain, side, neutral) else { return Ok(()) };
    called_off()?;
    let _flight = cache::Flight::take(&key);
    if cache::holds(&key) {
        return Ok(());
    }
    developed(path, exposure_gain, side, neutral, Route::WHOLE, &|| {})?.kept(&key);
    Ok(())
}

/// Whether `keep`'s decode is on disk already, dated as used; none of its pixels is read.
pub fn is_kept(path: &Path, exposure_gain: f32, side: usize, neutral: Neutral) -> bool {
    let cut = oni_settings::cut::of(path);
    let side = cut.as_ref().map_or(side, |c| cut::sided(c, side));
    let path = cut.as_ref().map_or(path, |c| &c.scan);
    keys(path, exposure_gain, side, neutral).0.is_some_and(|key| cache::holds(&key))
}

/// LibRaw's decode of `path`.
fn developed(path: &Path, exposure_gain: f32, side: usize, neutral: Neutral, route: Route, demosaicing: &dyn Fn()) -> Result<Developed, DecodeError> {
    // The flag outlives LibRaw's work, the last of it in this function.
    let watch = abandon::watching();
    let mut source = Source::open(path, route)?;
    let mut s = Session(unsafe { std::mem::zeroed() });
    let min_side = c_int::try_from(side).unwrap_or(0);
    let rc = unsafe { oni_open(source.name(), source.take(), exposure_gain, min_side, &mut s.0) };
    if rc != 0 {
        return Err(DecodeError(rc));
    }
    s.0.abandoned = watch.as_ref().map_or(std::ptr::null(), Abandon::as_ptr);
    let rc = source.told(|| s.unpack());
    if rc != 0 {
        return Err(DecodeError(rc));
    }
    let d = &s.0;
    let cam_xyz: M3 = [0, 1, 2].map(|r| d.cam_xyz[r].map(f64::from));
    let conv = conversion(d.colors, &cam_xyz, baseline(d.baseline_exposure), neutral).ok_or(DecodeError(NO_COLOUR_MATRIX))?;
    let (mut counts, mut pattern) = (std::ptr::null(), [0 as c_int; 6]);
    if d.half == 0 && unsafe { oni_mosaic(d, &mut counts, pattern.as_mut_ptr()) } == 0 {
        demosaicing();
    }
    let rc = unsafe { oni_process(&mut s.0, conv.mul.as_ptr()) };
    if rc != 0 {
        return Err(DecodeError(rc));
    }
    let d = &s.0;
    let (w, h) = (d.width as usize, d.height as usize);
    // The maker's default crop, the frame `CIRAWFilter` hands out: 6048 × 4032 of a D750's 6064 × 4040,
    // so a sidecar's fractions fall on the same pixels in either app.
    let mut inset = [0 as c_int; 4];
    unsafe { oni_inset(d, inset.as_mut_ptr()) };
    let factor = if d.half != 0 { 2 } else { 1 };
    let [cx, cy, cw, ch] = inset.map(|v| v.max(0) as usize / factor);
    let at = if cw > 0 && ch > 0 && cx + cw <= w && cy + ch <= h { (cx, cy, cw, ch) } else { (0, 0, w, h) };
    if std::env::var_os("ONI_DECODE_TRACE").is_some() {
        eprintln!(
            "mul {:?} baseline {} cam_xyz {:?}\nmatrix {:?}",
            conv.mul, d.baseline_exposure, d.cam_xyz, conv.matrix
        );
    }
    Ok(Developed { session: s, stride: w, at, matrix: conv.matrix, ceiling: conv.ceiling, factor })
}

#[cfg(test)]
mod tests;
