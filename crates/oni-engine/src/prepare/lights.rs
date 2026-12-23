//! What a photo gives its roll, its tails and its median, read once in its own window and kept beside its reduced copy:
//! a roll is then measured from what its photos already said, and only one moved since is read again.

use super::{uncropped, window_found};
use crate::render::copies;
use oni_measure::roll::Measured;
use oni_settings::PipelineSettings;
use oni_settings::cg::Rect;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// A reading as kept: the print of what it was read on, then what it read.
#[derive(Serialize, Deserialize)]
struct Kept<T> {
    print: String,
    read: T,
}

/// What a photo's tails say.
#[derive(Serialize, Deserialize)]
struct Lights {
    stops: [f32; 3],
    tails: [[f32; 2]; 3],
    median: Option<[f32; 3]>,
}

/// A kind of reading: the ending of its files, the bytes they take at most, and what else than the photo it was read on.
pub(super) struct Kind<'a> {
    pub ending: &'static str,
    pub cap: u64,
    pub on: &'a str,
}

/// 300 bytes a photo: some three thousand photos.
const LIGHTS: Kind = Kind { ending: "lights", cap: 1_000_000, on: "" };

/// The photo at `path` as its roll counts it, its histogram left out, on what `start` gives for `window`, else for the one
/// found on its scan: the reading kept, else one made now; none for a photo with nothing to place an end on.
pub fn of(path: &str, window: Option<Rect>, start: impl FnOnce(Rect) -> PipelineSettings) -> Option<Measured> {
    lights_with(copies::folder().as_deref(), path, window, start, |path, start| {
        crate::measuring::measurer()?.with(path, start, |r, copy| oni_measure::key::roll_measured(r, copy, path, start))
    })
}

fn lights_with(
    dir: Option<&Path>,
    path: &str,
    window: Option<Rect>,
    start: impl FnOnce(Rect) -> PipelineSettings,
    read: impl FnOnce(&str, &PipelineSettings) -> Option<Measured>,
) -> Option<Measured> {
    let read = |path: &str, start: &PipelineSettings| read(path, start).map(|Measured { stops, tails, median, .. }| Lights { stops, tails, median });
    let Lights { stops, tails, median } = kept_with(dir, &LIGHTS, path, window, start, read)?;
    Some(Measured { path: path.to_string(), stops, tails, median, counts: Vec::new() })
}

/// What `read` says of the photo at `path`, kept in `dir` as `kind` until the photo, its window or its settings move.
pub(super) fn kept_with<T: Serialize + DeserializeOwned>(
    dir: Option<&Path>,
    kind: &Kind,
    path: &str,
    window: Option<Rect>,
    start: impl FnOnce(Rect) -> PipelineSettings,
    read: impl FnOnce(&str, &PipelineSettings) -> Option<T>,
) -> Option<T> {
    let mut start = uncropped(&start(window.unwrap_or(Rect::UNIT)));
    let found = window.is_none();
    let kept = dir.and_then(|dir| {
        let print = oni_measure::key::roll_fingerprint(&start, &format!("{found} {}{}", kind.on, crate::measuring::facts(path, &start)?));
        Some((dir.join(format!("{:016x}.{}", copies::hashed(path), kind.ending)), print))
    });
    if let Some((at, print)) = &kept
        && let Some(k) = std::fs::read(at).ok().and_then(|b| serde_json::from_slice::<Kept<T>>(&b).ok())
        && k.print == *print
    {
        return Some(k.read);
    }
    if found {
        start.geometry.measure_window = Some(window_found::window_of(Path::new(path), &start.geometry));
    }
    let read = read(path, &start)?;
    let Some((at, print)) = kept else { return Some(read) };
    let k = Kept { print, read };
    // One the disk refuses is read again at the next ask.
    if let Ok(bytes) = serde_json::to_vec(&k)
        && let Some(dir) = at.parent()
        && std::fs::create_dir_all(dir).and_then(|()| oni_settings::atomic::cached_with(&at, |f| std::io::Write::write_all(f, &bytes))).is_ok()
    {
        oni_decode::cache::trim(dir, kind.ending, kind.cap);
    }
    Some(k.read)
}

#[cfg(test)]
mod tests {
    use super::*;
    use oni_settings::ConversionMode;
    use std::cell::Cell;

    /// A photo is read once for a window: asked again it answers from what was kept, its roll's lights or its look moved
    /// or not; moved to another window, or rewritten, it is read again.
    #[test]
    fn a_photo_is_read_once_for_each_window() {
        let dir = std::env::temp_dir().join(format!("oni-lights-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let photo = dir.join("photo.tif");
        oni_fixtures::tiff::pixels_tiff(&photo, 60, 40, |_, _| [0.4; 3]);
        let path = photo.to_string_lossy().into_owned();
        let reads = Cell::new(0);
        let ask = |window: Option<Rect>, s: &PipelineSettings| {
            let start = |w: Rect| oni_measure::roll::start(s, s.mode, w, None, 0.0);
            lights_with(Some(&dir.join("kept")), &path, window, start, |path, start| {
                reads.set(reads.get() + 1);
                let x = start.geometry.measure_window.unwrap().x as f32;
                Some(Measured { path: path.into(), stops: [0.0; 3], tails: [[x, 0.5]; 3], median: None, counts: vec![[1.0; 3]] })
            })
            .expect("read")
        };
        let mut s = PipelineSettings::rest(ConversionMode::Negative, false);
        let window = Some(Rect::new(0.1, 0.1, 0.8, 0.8));
        let first = ask(window, &s);
        s.print.contrast = 0.4;
        s.roll_reference = oni_measure::roll::generic(None, ConversionMode::Negative);
        assert_eq!(ask(window, &s).tails, first.tails);
        assert_eq!(reads.get(), 1, "kept through an edit and a roll's reference");
        // Twins: another window, the window found, and the file rewritten, are each read.
        assert_ne!(ask(Some(Rect::new(0.2, 0.1, 0.7, 0.8)), &s).tails, first.tails);
        assert_eq!(reads.get(), 2);
        ask(None, &s);
        ask(None, &s);
        assert_eq!(reads.get(), 3, "the window found is kept as its own");
        oni_fixtures::tiff::pixels_tiff(&photo, 90, 40, |_, _| [0.4; 3]);
        ask(None, &s);
        assert_eq!(reads.get(), 4);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
