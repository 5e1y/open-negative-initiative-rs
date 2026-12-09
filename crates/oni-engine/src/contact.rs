//! The contact sheet: each frame framed to a tile and laid five to a row above ONI's logo, numbered by its place on
//! its roll, shown by a window or printed as one file.

pub mod logo;
pub mod plate;
pub mod print;
pub mod sheet;
pub mod tiles;

pub use plate::{Inks, Lettering};
pub use print::{Captions, printed};

use crate::export::Target;
use crate::render::{self, Negative, Shared};
use crate::ticket::Asked;
use oni_colour::PaperCorrection;
use oni_export::{ExifMetadata, Failure, Settings};
use oni_settings::PipelineSettings;
use sheet::{Area, laid, reduced, source_side};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// Where frames of these sizes lie on their contact sheet, one still unmeasured on 3:2, the logo's
/// band from a full row on and the sheet's size, in the full sheet's pixels.
pub fn sheet_places(sizes: &[Option<(f64, f64)>]) -> (Vec<(f64, f64, f64, f64)>, Option<(f64, f64, f64, f64)>, (f64, f64)) {
    let s = laid(&sizes.iter().map(|s| s.unwrap_or(UNKNOWN)).collect::<Vec<_>>());
    (s.pictures, s.band, s.size)
}

/// The full sheet's size in whole pixels for frames of these sizes, as their contact sheet is drawn.
pub fn sheet_size(sizes: &[(f64, f64)]) -> (f64, f64) {
    let (w, h) = laid(sizes).drawn(1.0);
    (f64::from(w), f64::from(h))
}

/// Tiles a row, each tile's longest side and the gap between them, in pixels.
pub const COLUMNS: usize = 5;
pub const TILE: usize = 1024;
pub const GAP: usize = 30;
/// The sheet's margin and the band under each picture where its number lies, the rows' spacing,
/// the margin under the last row, and the numbers' size.
pub const MARGIN: usize = 2 * GAP;
pub const ROWS_APART: usize = 4 * GAP;
pub const FOOT: usize = 4 * MARGIN;
pub const NUMBER: usize = 56;
/// The logo's band across the sheet's bottom, under the foot and inside the margin: the logo a tile
/// wide, 246 by 64, stands 266 px tall.
pub const BAND: usize = 270;
/// A frame's proportions until its thumbnail or its source lands: 35 mm's.
pub const UNKNOWN: (f64, f64) = (3.0, 2.0);
/// Each frame's place on its roll from 1, its rank in its folder's shooting order; a frame its
/// folder does not list has none.
pub fn ranks(paths: &[String], folders: &HashMap<String, Vec<String>>) -> Vec<Option<usize>> {
    let rolls: HashMap<&str, HashMap<&str, usize>> = folders
        .iter()
        .map(|(folder, photos)| {
            let frames = photos.iter().enumerate().map(|(i, p)| (p.as_str(), i + 1)).collect();
            (folder.as_str(), frames)
        })
        .collect();
    paths
        .iter()
        .map(|p| rolls.get(oni_library::paths::parent(p).as_str()).and_then(|roll| roll.get(p.as_str()).copied()))
        .collect()
}

/// Where each numbered frame's number band starts on the full sheet: at its picture's bottom left.
pub fn under(numbers: &[Option<usize>], pictures: &[Area]) -> Vec<(f64, f64, usize)> {
    numbers.iter().zip(pictures).filter_map(|(n, &(x, y, _, h))| Some((x, y + h, (*n)?))).collect()
}

/// What a contact sheet writes: its frames in order, each roll's photos in shooting order to number them, the sizes
/// it was laid on where measured, the first line's metadata and its file.
pub struct ContactSheet {
    pub targets: Vec<Target>,
    pub folders: HashMap<String, Vec<String>>,
    pub sizes: Option<Vec<(f64, f64)>>,
    pub metadata: ExifMetadata,
    pub destination: PathBuf,
}

/// The sheet written on this thread: each frame checked against its file, the sheet printed in `export`'s space on
/// `inks`, then landed; `Ok(false)` once `stop` is raised.
pub fn write_contact_sheet(
    engine: &Shared,
    sheet: &ContactSheet,
    inks: Inks,
    export: &Settings,
    (ledger, replacing): (&mut oni_export::file::Ledger, bool),
    stop: &AtomicBool,
) -> Result<bool, Failure> {
    for t in &sheet.targets {
        oni_export::lands(&t.path, &sheet.destination, ledger, replacing)?;
    }
    let paths: Vec<String> = sheet.targets.iter().map(|t| oni_library::paths::normal(&t.path.to_string_lossy()).into_owned()).collect();
    let captions = Captions { numbers: ranks(&paths, &sheet.folders), inks };
    let Some(picture) = printed(engine, &sheet.targets, sheet.sizes.clone(), &captions, export.space(), stop)? else { return Ok(false) };
    let bytes = oni_export::file_bytes(picture, &PaperCorrection::default(), export, &sheet_metadata(sheet.metadata.clone()))?;
    oni_export::land(oni_export::Landing { path: &sheet.destination, ledger, replacing }, &bytes)?;
    Ok(true)
}

/// What a sheet states of its frames: the first line's artist, copyright and date, as shown; never a
/// camera, lens, ISO or film, which are each frame's own.
fn sheet_metadata(first: ExifMetadata) -> ExifMetadata {
    ExifMetadata { artist: first.artist, copyright: first.copyright, date: first.date, ..ExifMetadata::default() }
}

#[cfg(test)]
mod number_tests {
    use super::*;

    #[test]
    fn a_frame_is_numbered_by_its_place_in_its_folder() {
        let roll: Vec<String> = ["/R/a.RW2", "/R/b.RW2", "/R/c.RW2"].map(String::from).to_vec();
        let folders = HashMap::from([("/R".to_string(), roll.clone())]);
        let paths: Vec<String> = ["/R/c.RW2", "/R/a.RW2", "/S/x.RW2"].map(String::from).to_vec();
        assert_eq!(ranks(&paths, &folders), vec![Some(3), Some(1), None]);
        // Twin: the folder listed the other way round, the same pick reads the other numbers.
        let reversed = HashMap::from([("/R".to_string(), roll.into_iter().rev().collect())]);
        assert_eq!(ranks(&paths, &reversed), vec![Some(1), Some(3), None]);
    }

    #[test]
    fn a_number_lies_under_its_picture_whatever_its_side() {
        let sheet = laid(&[(3.0, 2.0), (2.0, 3.0), (3.0, 2.0)]);
        let laid = under(&[Some(1), Some(2), None], &sheet.pictures);
        let (x, y, _, h) = sheet.pictures[0];
        assert_eq!(laid[0], (x, y + h, 1), "at a landscape picture's bottom, inside its row");
        let (x, y, _, h) = sheet.pictures[1];
        assert_eq!(laid[1], (x, y + h, 2), "at a portrait one's, the row's own");
        assert!(laid[0].1 < laid[1].1, "twin: the landscape's band is not left at the row's bottom");
        // A frame with no number has no label.
        assert_eq!(laid.len(), 2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sheet_states_the_first_lines_artist_copyright_and_date_alone() {
        let line = |date: &str| ExifMetadata {
            camera: "Nikon Z f".into(),
            lens: "Nikkor 40".into(),
            film: "Portra 400".into(),
            iso: "400".into(),
            date: date.into(),
            artist: "A. Tester".into(),
            copyright: "© A. Tester".into(),
            ..ExifMetadata::default()
        };
        let stated = sheet_metadata(line("2026:09:14 16:46:19"));
        assert_eq!(stated, ExifMetadata { artist: "A. Tester".into(), copyright: "© A. Tester".into(), date: "2026:09:14 16:46:19".into(), ..ExifMetadata::default() });
        // Twin: a first line cleared of its date gives the sheet none.
        assert_eq!(sheet_metadata(line("")).date, "");
    }
}
