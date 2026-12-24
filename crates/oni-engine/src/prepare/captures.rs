//! How a roll's scans were exposed one against the other, so each is evened out to the settings most of them share.

use oni_library::capture::CaptureExposure;
use oni_settings::exif::Exposure;
use std::collections::HashMap;
use std::path::Path;

/// The settings the file at `path` was captured on, none where it tells no exposure: a RAW's as LibRaw reads them, each
/// maker keeping its ISO elsewhere, then its EXIF's for what LibRaw leaves out, the ISO of an Android DNG.
pub fn read(path: &str) -> Option<CaptureExposure> {
    let file = Path::new(path);
    if !oni_decode::is_raw(file) {
        return CaptureExposure::read(file);
    }
    let raw = oni_decode::camera::describe(file).ok()?;
    let told = |v: f32| (v.is_finite() && v > 0.0).then_some(f64::from(v));
    let mut read = Exposure { shutter: told(raw.shutter), aperture: told(raw.aperture), iso: told(raw.iso) };
    if read.shutter.is_none() || read.iso.is_none() {
        let own = oni_settings::exif::exposure(file);
        read = Exposure { shutter: read.shutter.or(own.shutter), aperture: read.aperture.or(own.aperture), iso: read.iso.or(own.iso) };
    }
    CaptureExposure::told(read, f64::from(raw.reach))
}

/// Each frame's exposure in stops off the one most of `paths` share, none where its file tells no exposure.
pub fn stops(paths: &[String]) -> impl Fn(&str) -> f32 + use<> {
    let read = crate::across::each(paths, |p| read(p));
    let offsets: HashMap<String, f32> = paths.iter().cloned().zip(CaptureExposure::offsets(&read)).collect();
    move |path: &str| offsets.get(path).copied().unwrap_or(0.0)
}

/// The stops of the photo at `path` joining a roll already evened out, from those of `by`, one of its photos, at `stops`.
pub fn joining(path: &str, by: &str, stops: f32) -> f32 {
    read(path).zip(read(by)).map_or(0.0, |(own, its)| own.stops_past(&its) + stops)
}

#[cfg(test)]
mod tests {
    use super::*;
    use oni_fixtures::dng::exposed_dng;

    /// Each RAW is evened out to the settings most of its roll shares, a photo joining later as it would have been.
    #[test]
    fn a_roll_of_raws_reads_each_frame_s_stops_off_its_common_settings() {
        let dir = oni_fixtures::scratch("captures");
        let shot = |name: &str, shutter, iso| {
            let path = dir.join(name);
            exposed_dng(&path, shutter, iso);
            path.to_string_lossy().into_owned()
        };
        let roll = [shot("a.dng", 200, 100), shot("b.dng", 100, 100), shot("c.dng", 200, 100), shot("d.dng", 200, 400)];
        let of = stops(&roll);
        let near = |read: f32, stops: f32| assert!((read - stops).abs() < 1e-4, "{read} for {stops}");
        for (path, expected) in roll.iter().zip([0.0, 1.0, 0.0, 2.0]) {
            near(of(path), expected);
        }
        let late = shot("e.dng", 50, 100);
        near(joining(&late, &roll[0], of(&roll[0])), 2.0);
        near(joining(&late, &roll[3], of(&roll[3])), 2.0);
        // Twins: read against the donor alone it would part from the roll, and a file that tells nothing is left as it is.
        near(joining(&late, &roll[3], 0.0), 0.0);
        let mute = dir.join("f.dng");
        oni_fixtures::dng::mosaic_dng(&mute);
        assert_eq!(joining(&mute.to_string_lossy(), &roll[3], 2.0), 0.0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The Lumix RW2s present: each tells its ISO, which its EXIF directory never holds.
    #[test]
    fn a_lumix_raw_tells_its_exposure() {
        let Some(dir) = oni_fixtures::lumix_dir("the Lumix exposures") else { return };
        let files: Vec<_> = std::fs::read_dir(dir).unwrap().filter_map(|e| Some(e.ok()?.path())).filter(|p| p.extension().is_some_and(|e| e == "RW2")).collect();
        assert!(!files.is_empty());
        for f in files {
            assert!(read(&f.to_string_lossy()).is_some());
            // Twin: the EXIF directory alone tells no ISO.
            assert_eq!(oni_settings::exif::exposure(&f).iso, None);
        }
    }
}
