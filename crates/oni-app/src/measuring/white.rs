//! Auto White Point read ahead and as a photo opens, apart from the balance: one reading of the photo before Lighting,
//! kept in its sidecar under its fingerprint and in this session, read again only when that moves; a rest alone lays it.

use oni_settings::{AutoWhite, PipelineSettings};
use std::path::Path;
use std::sync::Mutex;

/// Whites kept this session, newest last, so a photo with no sidecar yet keeps its reading; whether its sidecar holds it.
static KEPT: Mutex<Vec<(String, AutoWhite, bool)>> = Mutex::new(Vec::new());
const REMEMBERED: usize = 512;

fn remember(path: &str, white: AutoWhite, written: bool) {
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    kept.retain(|(p, w, _)| !(p == path && w.fingerprint == white.fingerprint));
    if kept.len() >= REMEMBERED {
        kept.remove(0);
    }
    kept.push((path.to_string(), white, written));
}

/// Writes `white` into the photo's sidecar where it has one; whether the sidecar holds it.
fn write(path: &str, white: &AutoWhite) -> bool {
    let (original, mosaic) = (Path::new(path), oni_decode::decodes_via_mosaic(Path::new(path)));
    let _ = oni_settings::sidecar::set_auto_white(original, mosaic, white);
    oni_settings::sidecar::auto_white(original, mosaic).as_ref() == Some(white)
}

/// The White point kept for the photo as it reads now, from this session or its sidecar; the reading reads the photo
/// before Lighting and its paper, as the balance's fingerprint takes it.
pub fn kept(path: &str, s: &PipelineSettings) -> Option<f32> {
    held(path, s, true)
}

/// `kept`; a reading this session holds is written into the sidecar only when `writing`, for the photo open as it is.
fn held(path: &str, s: &PipelineSettings, writing: bool) -> Option<f32> {
    let print = super::fingerprint(path, s)?;
    let held = KEPT.lock().unwrap_or_else(|e| e.into_inner()).iter().rev().find(|(p, w, _)| p == path && w.fingerprint == print).cloned();
    if let Some((_, white, written)) = held {
        // A photo read before its first edit wrote its sidecar keeps the reading there once it has one.
        if writing && !written && write(path, &white) {
            remember(path, white.clone(), true);
        }
        return Some(white.white);
    }
    let mosaic = oni_decode::decodes_via_mosaic(Path::new(path));
    let white = oni_settings::sidecar::auto_white(Path::new(path), mosaic).filter(|w| w.fingerprint == print)?;
    remember(path, white.clone(), true);
    Some(white.white)
}

/// The photo's White point kept, else read and kept; `None` where it reads nothing. Only the open photo's reaches its
/// sidecar: another's reads its sidecar's settings, a state its opening may change, and stays in this session.
pub fn read(path: &str, s: &PipelineSettings, open: bool) -> Option<f32> {
    if let Some(white) = held(path, s, open) {
        return Some(white);
    }
    let print = super::fingerprint(path, s)?;
    let white = oni_core::auto::Reads::white_point(super::measurer()?, path, s)?;
    // A file the reading read moved under it: nothing is kept.
    if super::fingerprint(path, s).as_ref() == Some(&print) {
        let kept = AutoWhite { fingerprint: print, white };
        let written = open && write(path, &kept);
        remember(path, kept, written);
    }
    Some(white)
}

#[cfg(test)]
mod tests {
    use super::*;
    use oni_settings::ConversionMode;
    use oni_settings::sidecar::{self, WriteOptions};

    /// A photo not open keeps its reading in this session alone; twin, opened as it was read, it reaches its sidecar.
    #[test]
    fn only_the_open_photos_reading_reaches_its_sidecar() {
        let dir = std::env::temp_dir().join(format!("oni-app-white-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("A.tif");
        oni_fixtures::tiff::graded_tiff(&file, 240, 160, 0.45);
        let rest = PipelineSettings::rest(ConversionMode::Digital, false);
        sidecar::write(&rest, &file, WriteOptions::default()).unwrap();
        let path = file.to_string_lossy().into_owned();
        if super::super::measurer().is_none() {
            return eprintln!("no adapter: the White point's reading is not exercised");
        }
        let white = read(&path, &rest, false).expect("the photo reads a White point");
        assert_eq!(sidecar::auto_white(&file, false), None, "a photo not open keeps its reading in this session alone");
        assert_eq!(read(&path, &rest, true), Some(white), "twin: opened as it was read, it reaches its sidecar");
        assert_eq!(sidecar::auto_white(&file, false).map(|w| w.white), Some(white));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
