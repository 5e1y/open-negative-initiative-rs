//! Scanning film on a Nikon Coolscan. Every call blocks while the scanner moves, for minutes at
//! times, so it runs off the interface's thread.

mod area;
mod coolscan;
mod depth;
pub mod file;
mod metering;
mod preview;
mod room;

pub use coolscan::Coolscan;
pub use nkscan::protocol::caps::film::FilmFormat;

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

/// The negative in the scanner, the only film ONI scans: the infrared and the cleaning follow it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Film {
    #[default]
    ColourNegative,
    BlackAndWhite,
}

impl Film {
    /// Silver stops infrared as it stops light: its mask would be the picture, not the dust.
    pub fn cleans(self) -> bool {
        self == Film::ColourNegative
    }
}

/// How red, green and blue are exposed. The scanner inverts nothing: the inversion is ONI's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Metered {
    /// One factor on the three channels, as a positive is metered: a negative keeps its mask, and its bare film room under full scale.
    #[default]
    Together,
    /// Each channel on its own, through Nikon's film curve: much of a negative's mask is exposed away.
    Separately,
}

/// How much of the film each scan holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Area {
    /// All the scanner reaches around the frame, up to halfway to the next: no crop but ONI's own.
    #[default]
    Whole,
    /// The frame as the scanner's framing found it.
    Frame,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    /// The scanner's place in the last `Scanners::list`.
    pub scanner: usize,
    pub film: Film,
    pub metered: Metered,
    pub area: Area,
    /// Asked for; `infrared` says whether the film allows it.
    pub remove_dust: bool,
    /// None scans at the scanner's optical resolution.
    pub dpi: Option<u16>,
    /// Readings of each line the scanner averages, 1 to 16.
    pub readings: u8,
    /// None takes the format the holder reports.
    pub format: Option<FilmFormat>,
    pub folder: PathBuf,
    /// What each file is named before its number.
    pub name: String,
}

impl Job {
    /// Metered with room for its bare film, the same along the roll: one exposure serves every strip, so
    /// the roll is measured as one.
    pub fn holds(&self) -> bool {
        self.metered == Metered::Together
    }

    /// The infrared is read only to clean the frame, and only where the film lets it through.
    pub fn infrared(&self) -> bool {
        self.remove_dust && self.film.cleans()
    }
}

/// The pass the frames were found on, the film's length across.
#[derive(Debug, Clone, PartialEq)]
pub struct Preview {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<[u8; 3]>,
}

/// A frame's first and last columns on the preview, and its first and last rows `across` the film.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub first: usize,
    pub last: usize,
    pub across: (usize, usize),
}

/// The strip to look over before it is scanned; a holder framed by its own geometry, or whose pass read nothing, has
/// no preview and no places.
#[derive(Debug, Clone, PartialEq)]
pub struct Strip {
    pub preview: Option<Preview>,
    pub places: Vec<Place>,
    pub frames: usize,
}

/// A frame to scan, by its place in the strip, moved by columns of the preview.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    pub frame: usize,
    pub moved: i32,
}

/// Holds the scan, its film loaded, until the frames are chosen; none cancels it.
pub type Review<'a> = &'a mut dyn FnMut(Strip) -> Option<Vec<Choice>>;

/// The exposures the whole strip is scanned at, in the scanner's units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Exposure {
    pub red: Option<u32>,
    pub green: Option<u32>,
    pub blue: Option<u32>,
    pub infrared: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dust {
    /// Not asked for, or black and white film.
    Left,
    Removed,
    /// The frame gave nothing to calibrate on: it is kept as scanned, its dust with it.
    Failed,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    FindingFrames { fraction: f32 },
    /// The bits a channel the frames are scanned at, the most the scanner lists, told before they are chosen.
    Depth(u8),
    /// The strip takes the exposure its roll was begun at, off its scans: nothing is metered.
    Kept,
    /// Frames count from one, among those chosen.
    Metering { frame: usize, fraction: f32 },
    Metered(Exposure),
    /// The room left to what frame `frame` scans: the driver's exposure, the coarse level of full scale read at the share
    /// `read` of the strip's, the share kept, the strip's exposure from there on, and the columns read, of how many.
    Room { frame: usize, metered: Exposure, level: f64, read: f64, kept: f64, strip: Exposure, columns: std::ops::Range<usize>, of: usize },
    Scanning { frame: usize, fraction: f32 },
    /// `focused` is false where the scanner looked for the focus and did not reach it: the frame may be soft.
    Saved { frame: usize, path: PathBuf, dust: Dust, whole: bool, focused: bool },
}

#[derive(Debug)]
pub enum Error {
    /// The scanner listed is unplugged since.
    Gone,
    NoFilm,
    NoFrames,
    /// The roll's exposure may lie in a scan the cloud keeps away, and no scan on the disk holds it.
    Away,
    /// The scanner gave nothing for this frame.
    Empty { frame: usize },
    Cancelled,
    /// The scanner's own words, in English.
    Scanner(String),
    Disk(std::io::Error),
}

/// The scanners attached: the hardware's in the app, a check's own in its place.
pub trait Scanners: Send + Sync {
    /// Each scanner's name, in the order `Job::scanner` counts.
    fn list(&self) -> Vec<String>;

    /// The frames `review` chose, each saved as it comes; `stop` ends it, the saved ones kept.
    fn scan(&self, job: &Job, stop: &AtomicBool, review: Review, on: &mut dyn FnMut(Event)) -> Result<(), Error>;

    /// The film given back; false where the holder is taken out by hand.
    fn eject(&self, scanner: usize) -> Result<bool, Error>;
}

/// No scanner and nothing asked of the machine's, as every check and bench runs.
pub struct NoScanner;

impl Scanners for NoScanner {
    fn list(&self) -> Vec<String> {
        Vec::new()
    }

    fn scan(&self, _: &Job, _: &AtomicBool, _: Review, _: &mut dyn FnMut(Event)) -> Result<(), Error> {
        Err(Error::Gone)
    }

    fn eject(&self, _: usize) -> Result<bool, Error> {
        Err(Error::Gone)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(film: Film, remove_dust: bool) -> Job {
        Job {
            scanner: 0,
            film,
            metered: Metered::default(),
            area: Area::default(),
            remove_dust,
            dpi: None,
            readings: 1,
            format: None,
            folder: PathBuf::new(),
            name: String::new(),
        }
    }

    #[test]
    fn infrared_is_read_on_colour_film_when_asked_and_never_on_silver() {
        assert!(job(Film::ColourNegative, true).infrared());
        assert!(!job(Film::ColourNegative, false).infrared());
        assert!(!job(Film::BlackAndWhite, true).infrared());
    }
}
