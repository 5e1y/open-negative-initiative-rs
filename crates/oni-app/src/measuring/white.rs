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
    let print = super::fingerprint(path, s)?;
    let held = KEPT.lock().unwrap_or_else(|e| e.into_inner()).iter().rev().find(|(p, w, _)| p == path && w.fingerprint == print).cloned();
    if let Some((_, white, written)) = held {
        // A photo read before its first edit wrote its sidecar keeps the reading there once it has one.
        if !written && write(path, &white) {
            remember(path, white.clone(), true);
        }
        return Some(white.white);
    }
    let mosaic = oni_decode::decodes_via_mosaic(Path::new(path));
    let white = oni_settings::sidecar::auto_white(Path::new(path), mosaic).filter(|w| w.fingerprint == print)?;
    remember(path, white.clone(), true);
    Some(white.white)
}

/// The photo's White point kept, else read and kept; `None` where it reads nothing.
pub fn read(path: &str, s: &PipelineSettings) -> Option<f32> {
    if let Some(white) = kept(path, s) {
        return Some(white);
    }
    let print = super::fingerprint(path, s)?;
    let white = oni_core::auto::Reads::white_point(super::measurer()?, path, s)?;
    // A file the reading read moved under it: nothing is kept.
    if super::fingerprint(path, s).as_ref() == Some(&print) {
        let kept = AutoWhite { fingerprint: print, white };
        let written = write(path, &kept);
        remember(path, kept, written);
    }
    Some(white)
}
