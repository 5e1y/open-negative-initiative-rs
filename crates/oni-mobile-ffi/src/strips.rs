//! Scans holding several pictures, a strip of film or two half frames: found as a roll or a photo is added, shown with where
//! they part, and cut so each picture stands as a photo of its own, the scan left as it is.

use crate::roll::{Window, system};
use crate::{Core, Done, Picture, failed, loose};
use oni_engine::display::Screen;
use oni_engine::prepare::strips;
use oni_settings::cut::{self, Frame};
use oni_settings::frame::{FlatField, Geometry};
use oni_settings::{PipelineSettings, sidecar};
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

/// A scan and the pictures on it, each a share of the scan as it stands upright, in their order.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct Strip {
    pub scan: String,
    /// The scan's size, in pixels.
    pub width: u32,
    pub height: u32,
    pub frames: Vec<Window>,
}

fn strip(scan: &Path, frames: &[Frame]) -> Option<Strip> {
    let (width, height) = oni_decode::full_size(scan)?;
    let frames = frames.iter().map(|f| Window { x: f.left, y: f.top, width: f.right - f.left, height: f.bottom - f.top }).collect();
    Some(Strip { scan: scan.to_string_lossy().into_owned(), width: width as u32, height: height as u32, frames })
}

/// The scans among `photos` that hold several pictures, with where each lies: a roll's scans are read alike. A photo already
/// cut from a scan holds one. Reads previews, off the main thread.
#[uniffi::export]
pub fn strips_among(photos: Vec<String>) -> Vec<Strip> {
    let whole: Vec<String> = photos.into_iter().filter(|p| !cut::is_cut(Path::new(p))).collect();
    let found = strips::over(&whole);
    whole.iter().zip(&found).filter(|(_, f)| !f.is_empty()).filter_map(|(p, f)| strip(Path::new(p), f)).collect()
}

/// `photo`'s scan with its pictures for the hand to move: those it is cut into in `folder`, else those it seems to hold, else
/// its two halves. None for a file unread.
#[uniffi::export]
pub fn strip_of(folder: String, photo: String) -> Option<Strip> {
    let scan = cut::source(Path::new(&photo)).into_owned();
    let laid: Vec<Frame> = cut::laid(&scan, Path::new(&folder)).iter().filter_map(|p| cut::of(p)).map(|c| c.frame).collect();
    let frames = if laid.is_empty() { strips::seeming(&scan) } else { laid };
    strip(&scan, &frames)
}

/// The scan at `scan` as its file holds it, no longer than about `side`: what its cuts are drawn over.
#[uniffi::export]
pub fn strip_picture(scan: String, side: u32) -> Option<Picture> {
    oni_engine::preview::preview(Path::new(&scan), side.max(1) as usize, Screen::Srgb, &Geometry::default()).map(Picture::of)
}

#[uniffi::export]
impl Core {
    /// The paths of the open roll's photos, in order: what `strips_among` reads and `strip_of` names one by.
    pub fn photo_paths(&self) -> Vec<String> {
        self.paths.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// `cuts`' scans cut into their frames in `folder`, a roll's or the loose photos'; one with none is whole again.
    /// A frame that did not move keeps its settings, a new one takes its scan's. Returns the photos they now stand as.
    pub fn cut_strips(&self, folder: String, cuts: Vec<Strip>) -> Done<Vec<String>> {
        let refused = self.lock().store.flush();
        if let Some(why) = refused {
            return Err(failed(why));
        }
        let folder = Path::new(&folder);
        let mut list = loose::is_loose(folder).then(|| loose::listed(folder));
        let mut out = Vec::new();
        for c in cuts {
            let scan = Path::new(&c.scan);
            let frames: Vec<Frame> = c.frames.iter().map(|f| Frame { left: f.x, top: f.y, right: f.x + f.width, bottom: f.y + f.height }).collect();
            let text = |p: &PathBuf| p.to_string_lossy().into_owned();
            let stood: Vec<String> = cut::laid(scan, folder).iter().map(text).chain([c.scan.clone()]).collect();
            let laid = cut::lay(scan, folder, &frames).map_err(|e| failed(system(&e)))?;
            handed(scan, folder, list.is_some(), &laid).map_err(failed)?;
            let photos: Vec<String> = if laid.is_empty() { vec![c.scan] } else { laid.iter().map(text).collect() };
            if let Some(list) = &mut list
                && let Some(at) = list.iter().position(|p| stood.contains(p))
            {
                list.retain(|p| !stood.contains(p));
                list.splice(at..at, photos.iter().cloned());
            }
            out.extend(photos);
        }
        if let Some(list) = list {
            loose::list(folder, &list)?;
        }
        Ok(out)
    }
}

/// `scan`'s settings on those of its pictures `laid` that have none, where it was prepared; what lies at a place on the scan
/// (its crop, its window, its dust, its flat-field) is no picture's.
fn handed(scan: &Path, folder: &Path, apart: bool, laid: &[PathBuf]) -> Result<(), String> {
    if apart {
        sidecar::keep_apart(folder, laid.iter().cloned().chain([scan.to_path_buf()]));
    }
    if !oni_engine::prepare::prepared(&scan.to_string_lossy()) {
        return Ok(());
    }
    let Ok(read) = sidecar::read(scan, oni_decode::decodes_via_mosaic(scan)) else { return Ok(()) };
    let own = read.settings;
    let g = &own.geometry;
    let geometry = Geometry { quarter_turns: g.quarter_turns, mirrored: g.mirrored, mirrored_vertically: g.mirrored_vertically, ..Geometry::default() };
    let settings = PipelineSettings { geometry, corrections: Vec::new(), flat_field: FlatField::default(), ..own };
    for cut in laid.iter().filter(|c| !sidecar::url_for(c).exists()) {
        sidecar::write(&settings, cut, Default::default()).map_err(|e| e.to_string())?;
    }
    Ok(())
}
