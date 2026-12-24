//! The camera a RAW names, read from its metadata by LibRaw without decoding a pixel.

use crate::DecodeError;
use crate::source::{Route, Source};
use std::ffi::CStr;
use std::os::raw::{c_char, c_float, c_int, c_void};
use std::path::Path;

unsafe extern "C" {
    fn oni_identify(path: *const c_char, stream: *mut c_void, make: *mut c_char, model: *mut c_char, dng: *mut c_int) -> c_int;
    fn oni_describe(path: *const c_char, stream: *mut c_void, out: *mut Described) -> c_int;
}

#[repr(C)]
struct Described {
    make: [c_char; 64],
    model: [c_char; 64],
    lens: [c_char; 128],
    artist: [c_char; 64],
    iso: c_float,
    shutter: c_float,
    aperture: c_float,
    reach: c_float,
    cam_mul: [c_float; 4],
    pre_mul: [c_float; 4],
}

/// What a RAW says of its making, as LibRaw reads it: maker and model as it names them, the lens
/// the EXIF names, the artist, the ISO, the shutter in seconds, the f-number; empty or zero where the file says nothing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Description {
    pub make: String,
    pub model: String,
    pub lens: String,
    pub artist: String,
    pub iso: f32,
    pub shutter: f32,
    pub aperture: f32,
    /// Where the white level a decode is divided by lies in the counts' range: a body halves it on an ISO under its lowest.
    pub reach: f32,
    /// How far past daylight the as-shot balance lifts blue over red, a log: 0 in daylight and where the file says none.
    pub blue_lift: f32,
}

/// `path`'s description from its metadata alone; an error for a file LibRaw cannot open.
pub fn describe(path: &Path) -> Result<Description, DecodeError> {
    let path = &*oni_settings::cut::source(path);
    let mut source = Source::open(path, Route::PLATFORM)?;
    let mut out = Described {
        make: [0; 64],
        model: [0; 64],
        lens: [0; 128],
        artist: [0; 64],
        iso: 0.0,
        shutter: 0.0,
        aperture: 0.0,
        reach: 0.0,
        cam_mul: [0.0; 4],
        pre_mul: [0.0; 4],
    };
    let rc = unsafe { oni_describe(source.name(), source.take(), &mut out) };
    if rc != 0 {
        return Err(DecodeError(rc));
    }
    // SAFETY: the shim copies one byte short of each buffer, which it zeroed first.
    let text = |b: &[c_char]| unsafe { CStr::from_ptr(b.as_ptr()) }.to_string_lossy().trim().to_string();
    Ok(Description {
        make: text(&out.make),
        model: text(&out.model),
        lens: text(&out.lens),
        artist: text(&out.artist),
        iso: out.iso,
        shutter: out.shutter,
        aperture: out.aperture,
        reach: out.reach,
        blue_lift: blue_lift(out.cam_mul, out.pre_mul),
    })
}

/// The log of `shot`'s blue over red against `daylight`'s; 0 where either holds no gain.
fn blue_lift(shot: [f32; 4], daylight: [f32; 4]) -> f32 {
    let lift = (shot[2] / shot[0] * daylight[0] / daylight[2]).ln();
    if lift.is_finite() { lift } else { 0.0 }
}

/// Maker and model as LibRaw names them, so two files of one body always share a key.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Camera {
    pub make: String,
    pub model: String,
    pub dng: bool,
}

/// The camera `path` was made by; an error for a file LibRaw cannot open.
pub fn identify(path: &Path) -> Result<Camera, DecodeError> {
    identify_by(path, Route::PLATFORM)
}

pub(crate) fn identify_by(path: &Path, route: Route) -> Result<Camera, DecodeError> {
    let path = &*oni_settings::cut::source(path);
    let mut source = Source::open(path, route)?;
    let (mut make, mut model, mut dng) = ([0 as c_char; 64], [0 as c_char; 64], 0 as c_int);
    let rc = unsafe { oni_identify(source.name(), source.take(), make.as_mut_ptr(), model.as_mut_ptr(), &mut dng) };
    if rc != 0 {
        return Err(DecodeError(rc));
    }
    // SAFETY: the shim terminates both buffers within their 64 bytes.
    let text = |b: &[c_char; 64]| unsafe { CStr::from_ptr(b.as_ptr()) }.to_string_lossy().trim().to_string();
    Ok(Camera { make: text(&make), model: text(&model), dng: dng != 0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A balance picked on orange film lifts blue far past daylight, a tungsten one half as far; a file telling none, not at all.
    #[test]
    fn a_balance_is_told_against_the_cameras_own_daylight() {
        let daylight = [2.26, 1.0, 1.23, 1.0];
        assert!((blue_lift([1.04, 1.0, 3.36, 1.0], daylight) - 1.78).abs() < 0.01);
        assert!(blue_lift([1.4, 1.0, 2.2, 1.0], daylight) < 1.1);
        assert_eq!(blue_lift([0.0; 4], daylight), 0.0);
        // Twin: the gains alone, their camera's daylight left out, tell the tungsten one and the film's apart by less.
        assert!((blue_lift([1.04, 1.0, 3.36, 1.0], [1.0; 4]) - 1.78).abs() > 0.5);
    }

    #[test]
    fn a_file_that_is_no_raw_names_no_camera() {
        let dir = std::env::temp_dir().join(format!("oni-identify-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let text = dir.join("scan.NEF");
        std::fs::write(&text, b"not a RAW").unwrap();
        assert!(identify(&text).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
