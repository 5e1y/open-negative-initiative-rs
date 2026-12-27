//! The contact sheet: each frame framed to a tile and laid five to a row above ONI's logo, numbered by its place on
//! its roll, shown by a window or printed as one file.

pub mod logo;
pub mod plate;
pub mod print;
pub mod sheet;
pub mod tiles;

pub use plate::{Inks, Lettering};
pub use print::Captions;

use crate::export::Target;
use crate::export::batch::Stage;
use crate::render::{self, Negative, Shared};
use oni_colour::PaperCorrection;
use oni_export::{ExifMetadata, Failure, Settings};
use oni_settings::PipelineSettings;
use sheet::{Area, laid, reduced, source_side};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// Tiles a row, each tile's longest side and the gap between them, in pixels.
pub const COLUMNS: usize = 5;
pub const TILE: usize = 1024;
pub const GAP: usize = 30;
/// The sheet's margin and the band under each picture where its number lies, the rows' spacing,
/// the margin under the last row, and the numbers' size.
pub const MARGIN: usize = 2 * GAP;
pub(crate) const ROWS_APART: usize = 4 * GAP;
pub const FOOT: usize = 4 * MARGIN;
pub const NUMBER: usize = 56;
/// A frame's proportions before its decode tells them.
pub const UNKNOWN: (f64, f64) = (3.0, 2.0);
/// The logo's band across the sheet's bottom, under the foot and inside the margin: the logo a tile
/// wide, 246 by 64, stands 266 px tall.
pub const BAND: usize = 270;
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

/// What hears a sheet's frames as it is written: the stage each has reached, then each one done. `()` hears nothing.
pub trait Told: Sync {
    fn reached(&self, _frame: usize, _stage: Stage) {}
    fn landed(&self, _frame: usize) {}
}

impl Told for () {}

/// Why a sheet was not written, and the frame it met, none where no frame is the cause.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Refused {
    pub frame: Option<usize>,
    pub why: Failure,
}

impl Refused {
    fn on(frame: usize) -> impl Fn(Failure) -> Refused {
        move |why| Refused { frame: Some(frame), why }
    }
}

impl From<Failure> for Refused {
    fn from(why: Failure) -> Refused {
        Refused { frame: None, why }
    }
}

/// The rows a band asks for, and the bands compressed at once: what a sheet written as it is painted holds of itself.
const BAND_ROWS: usize = 512;
const BANDS: usize = 4;

/// The sheet written on this thread: each frame checked against its file, the sheet painted in `export`'s space on
/// `inks`, a JPEG compressed band by band so no sheet is ever held whole, then landed; `Ok(false)` once `stop` is raised.
pub fn write_contact_sheet(
    engine: &Shared,
    sheet: &ContactSheet,
    inks: Inks,
    export: &Settings,
    (ledger, replacing): (&mut oni_export::file::Ledger, bool),
    stop: &AtomicBool,
    told: &dyn Told,
) -> Result<bool, Refused> {
    for (i, t) in sheet.targets.iter().enumerate() {
        oni_export::lands(&t.path, &sheet.destination, ledger, replacing).map_err(Refused::on(i))?;
    }
    let paths: Vec<String> = sheet.targets.iter().map(|t| oni_library::paths::normal(&t.path.to_string_lossy()).into_owned()).collect();
    let captions = Captions { numbers: ranks(&paths, &sheet.folders), inks };
    let metadata = sheet_metadata(sheet.metadata.clone());
    let streamed = |w, h| oni_export::streamed_rows(export, w, h, BAND_ROWS);
    // The last frames are done once the file is on disk, those of every other row once their band is painted.
    let count = sheet.targets.len();
    let mut left = 0..count;
    let mut height = 0;
    let (mut width, mut strips) = (0, Vec::new());
    let mut whole = None;
    let paper = PaperCorrection::default();
    let painted = std::thread::scope(|scope| {
        let mut compressing = VecDeque::new();
        let mut joined = |one: std::thread::ScopedJoinHandle<Result<oni_export::Strip, Failure>>| one.join().unwrap_or(Err(Failure::Render)).map(|s| strips.push(s));
        let painted = print::painted(engine, &sheet.targets, sheet.sizes.clone(), &captions, export.space(), stop, told, &|w, h| streamed(w, h).unwrap_or(h), |band| {
            (width, height) = (band.picture.width, band.height);
            match streamed(band.picture.width, band.height) {
                None => whole = Some(band.picture),
                Some(rows) => {
                    if compressing.len() == BANDS {
                        compressing.pop_front().map_or(Ok(()), &mut joined)?;
                    }
                    let (first, paper, metadata) = (band.at == 0, &paper, &metadata);
                    compressing.push_back(scope.spawn(move || oni_export::strip_bytes(band.picture, rows, first, paper, export, metadata)));
                }
            }
            if band.ends.end < count {
                left.start = band.ends.end;
                band.ends.for_each(|i| told.landed(i));
            }
            Ok(())
        })?;
        compressing.into_iter().try_for_each(joined)?;
        Ok::<bool, Refused>(painted)
    })?;
    if !painted {
        return Ok(false);
    }
    let bytes = match whole {
        Some(picture) => oni_export::file_bytes(picture, &paper, export, &metadata)?,
        None => oni_export::streamed::joined(strips, (width, height), export, &metadata)?,
    };
    left.clone().for_each(|i| told.reached(i, Stage::Writing));
    oni_export::land(oni_export::Landing { path: &sheet.destination, ledger, replacing }, &bytes)?;
    left.for_each(|i| told.landed(i));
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

#[cfg(test)]
#[path = "contact/written_tests.rs"]
mod written_tests;
