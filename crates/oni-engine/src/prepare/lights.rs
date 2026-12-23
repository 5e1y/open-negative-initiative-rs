//! What a photo gives its roll, its tails and its median, read once in its own window and kept beside its reduced copy:
//! a roll is then measured from what its photos already said, and only one moved since is read again.

use super::{uncropped, window_found};
use crate::render::copies;
use oni_measure::roll::Measured;
use oni_settings::PipelineSettings;
use oni_settings::cg::Rect;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// A reading as kept: the print of what it was read on, then what it read.
#[derive(Serialize, Deserialize)]
struct Kept {
    print: String,
    stops: [f32; 3],
    tails: [[f32; 2]; 3],
    median: Option<[f32; 3]>,
}

const KIND: &str = "lights";

/// The bytes the readings take at most, 300 a photo: some three thousand photos.
const CAP: u64 = 1_000_000;

/// The photo at `path` as its roll counts it, its histogram left out, on what `start` gives for `window`, else for the one
/// found on its scan: the reading kept, else one made now; none for a photo with nothing to place an end on.
pub fn of(path: &str, window: Option<Rect>, start: impl FnOnce(Rect) -> PipelineSettings) -> Option<Measured> {
    read_with(copies::folder().as_deref(), path, window, start, |path, start| {
        crate::measuring::measurer()?.with(path, start, |r, copy| oni_measure::key::roll_measured(r, copy, path, start))
    })
}

fn read_with(
    dir: Option<&Path>,
    path: &str,
    window: Option<Rect>,
    start: impl FnOnce(Rect) -> PipelineSettings,
    read: impl FnOnce(&str, &PipelineSettings) -> Option<Measured>,
) -> Option<Measured> {
    let of = |k: Kept| Measured { path: path.to_string(), stops: k.stops, tails: k.tails, median: k.median, counts: Vec::new() };
    let start = uncropped(&start(window.unwrap_or(Rect::UNIT)));
    let found = window.is_none();
    let kept = dir.and_then(|dir| {
        let print = oni_measure::key::roll_fingerprint(&start, &format!("{found} {}", crate::measuring::facts(path, &start)?));
        Some((file(dir, path), print))
    });
    if let Some((at, print)) = &kept
        && let Some(k) = std::fs::read(at).ok().and_then(|b| serde_json::from_slice::<Kept>(&b).ok())
        && k.print == *print
    {
        return Some(of(k));
    }
    let mut start = start;
    if found {
        start.geometry.measure_window = Some(window_found::window_of(Path::new(path), &start.geometry));
    }
    let Measured { stops, tails, median, .. } = read(path, &start)?;
    let mut k = Kept { print: String::new(), stops, tails, median };
    if let Some((at, print)) = kept {
        k.print = print;
        // One the disk refuses is read again at the next ask.
        if let Ok(bytes) = serde_json::to_vec(&k)
            && let Some(dir) = at.parent()
            && std::fs::create_dir_all(dir).and_then(|()| oni_settings::atomic::cached_with(&at, |f| std::io::Write::write_all(f, &bytes))).is_ok()
        {
            oni_decode::cache::trim(dir, KIND, CAP);
        }
    }
    Some(of(k))
}

fn file(dir: &Path, path: &str) -> PathBuf {
    dir.join(format!("{:016x}.{KIND}", copies::hashed(path)))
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
            read_with(Some(&dir.join("kept")), &path, window, start, |path, start| {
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
