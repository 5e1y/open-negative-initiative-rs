//! Auto White Point read ahead and as a photo opens, apart from the balance: one reading of the photo before Lighting,
//! kept in its sidecar under its fingerprint and in this session, read again only when that moves; a rest alone lays it.

use oni_settings::{AutoWhite, PipelineSettings};
use std::path::Path;
use std::sync::Mutex;

/// Whites kept this session, newest last, so a photo with no sidecar yet keeps its reading; whether its sidecar holds it.
static KEPT: Mutex<Vec<(String, AutoWhite, bool)>> = Mutex::new(Vec::new());
const REMEMBERED: usize = 512;
/// The state each photo open was last asked for, as the hand left it: a reading of an earlier one never reaches its sidecar.
static ASKED: Mutex<Vec<(String, PipelineSettings)>> = Mutex::new(Vec::new());

/// The open photo asked for as it shows now, so a reading under way of an earlier state stays out of its sidecar; its
/// settings kept, their fingerprint read off the interface thread as a reading ends.
pub fn asked(path: &str, s: &PipelineSettings) {
    let mut asked = ASKED.lock().unwrap_or_else(|e| e.into_inner());
    asked.retain(|(p, _)| p != path);
    if asked.len() >= REMEMBERED {
        asked.remove(0);
    }
    asked.push((path.to_string(), s.clone()));
}

/// Whether `print` is the state the photo was last asked for, or none was asked.
fn current(path: &str, print: &str) -> bool {
    let asked = ASKED.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(p, _)| p == path).map(|(_, s)| s.clone());
    asked.is_none_or(|s| super::fingerprint(path, &s).as_deref() == Some(print))
}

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
        if writing && !written && current(path, &print) && write(path, &white) {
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
    if !oni_core::auto::whitens(s) {
        return None;
    }
    if let Some(white) = held(path, s, open) {
        return Some(white);
    }
    let print = super::fingerprint(path, s)?;
    let white = oni_core::auto::Reads::white_point(super::measurer()?, path, s)?;
    // A file the reading read moved under it: nothing is kept.
    if super::fingerprint(path, s).as_ref() == Some(&print) {
        let kept = AutoWhite { fingerprint: print, white };
        let written = open && current(path, &kept.fingerprint) && write(path, &kept);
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
        let rest = PipelineSettings::rest(ConversionMode::Negative, false);
        sidecar::write(&rest, &file, WriteOptions::default()).unwrap();
        let path = file.to_string_lossy().into_owned();
        if super::super::measurer().is_none() {
            return eprintln!("no adapter: the White point's reading is not exercised");
        }
        let white = read(&path, &rest, false).expect("the photo reads a White point");
        assert_eq!(sidecar::auto_white(&file, false), None, "a photo not open keeps its reading in this session alone");
        assert_eq!(read(&path, &rest, true), Some(white), "twin: opened as it was read, it reaches its sidecar");
        assert_eq!(sidecar::auto_white(&file, false).map(|w| w.white), Some(white));
        // A digital photo is never read, open or not: its white is its sensor's saturation.
        let digital = PipelineSettings::rest(ConversionMode::Digital, false);
        assert_eq!((read(&path, &digital, true), super::super::white_point(&path, &digital)), (None, None));
        assert!(super::super::white_point(&path, &rest).is_some(), "twin: the same file as a negative is");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The open photo's reading of a state it has since left stays out of its sidecar; twin, the state asked is written.
    #[test]
    fn a_reading_of_a_state_left_never_reaches_the_sidecar() {
        let dir = std::env::temp_dir().join(format!("oni-app-white-left-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("A.tif");
        oni_fixtures::tiff::graded_tiff(&file, 240, 160, 0.45);
        let rest = PipelineSettings::rest(ConversionMode::Negative, false);
        // The state left, and the one asked: the same photo once its red white moved, as a base picked moves it.
        let (left, mut now) = (rest.clone(), rest.clone());
        now.levels.red.white *= 0.9;
        sidecar::write(&rest, &file, WriteOptions::default()).unwrap();
        let path = file.to_string_lossy().into_owned();
        if super::super::measurer().is_none() {
            return eprintln!("no adapter: the White point's reading is not exercised");
        }
        assert_ne!(super::super::fingerprint(&path, &left), super::super::fingerprint(&path, &now));
        asked(&path, &now);
        read(&path, &left, true).expect("the earlier state reads a White point");
        assert_eq!(sidecar::auto_white(&file, false), None, "the state left is never written");
        let white = read(&path, &now, true).expect("the state asked reads a White point");
        assert_eq!(sidecar::auto_white(&file, false).map(|w| w.white), Some(white), "twin: the state asked is");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
