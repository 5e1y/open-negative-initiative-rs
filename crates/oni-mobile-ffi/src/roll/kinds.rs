//! What a roll and its photos are to the phone, as the bindings carry them.

use super::*;

/// The film a roll is prepared on, negatives alone; a single photo may also be a digital one, shot on a virtual film.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum Film {
    Colour,
    Monochrome,
    Digital,
}

impl Film {
    /// The film a photo's conversion reads, none for a mode the phone does not prepare.
    pub(super) fn of(mode: ConversionMode) -> Option<Film> {
        match mode {
            ConversionMode::Negative => Some(Film::Colour),
            ConversionMode::Monochrome => Some(Film::Monochrome),
            _ => None,
        }
    }

    /// The film a single photo stands on: a digital photo's, else its negative's.
    pub(crate) fn of_photo(s: &PipelineSettings) -> Option<Film> {
        if s.mode == ConversionMode::Digital { Some(Film::Digital) } else { Film::of(s.mode) }
    }

    pub(crate) fn mode(self) -> ConversionMode {
        match self {
            Film::Colour => ConversionMode::Negative,
            Film::Monochrome => ConversionMode::Monochrome,
            Film::Digital => ConversionMode::Digital,
        }
    }
}

/// The roll's folder: its photos' names and whether each was prepared.
#[derive(uniffi::Record)]
pub struct Roll {
    pub name: String,
    pub photos: Vec<String>,
    pub prepared: Vec<bool>,
    /// Why no sidecar can be written in the roll's folder, the system's own words; none when one can.
    pub refusal: Option<String>,
    /// The film and stock it was prepared on, which preparing it again starts from; none for a roll never prepared.
    pub film: Option<Film>,
    pub stock: Option<String>,
    /// That stock's name in the app's language; none for a roll never prepared or a stock no file defines.
    pub stock_name: Option<String>,
}

#[derive(uniffi::Record)]
pub struct Stock {
    pub key: String,
    pub name: String,
}

#[derive(uniffi::Record)]
pub struct Brand {
    pub name: String,
    pub stocks: Vec<Stock>,
}

/// A rectangle in fractions of the picture shown, its origin at the top left.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct Window {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// A photo's size, in pixels.
#[derive(uniffi::Record, Clone, Copy, Debug, PartialEq)]
pub struct Extent {
    pub width: f64,
    pub height: f64,
}

/// Where a negative's whites stand: on its film's proportions, reaching the lights read, or each channel's on its own.
#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whites {
    Film,
    Extremes,
}

impl From<Whites> for oni_settings::frame::Whites {
    fn from(w: Whites) -> Self {
        match w {
            Whites::Film => Self::Film,
            Whites::Extremes => Self::Extremes,
        }
    }
}

impl From<oni_settings::frame::Whites> for Whites {
    fn from(w: oni_settings::frame::Whites) -> Self {
        match w {
            oni_settings::frame::Whites::Film => Self::Film,
            oni_settings::frame::Whites::Extremes => Self::Extremes,
        }
    }
}

/// The open photo as the screen lays its keys.
#[derive(uniffi::Record)]
pub struct Photo {
    pub index: u32,
    pub name: String,
    pub awaiting_base: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    /// Its quarter turns counter-clockwise, 0 to 3, and whether it is flipped left to right, as its settings hold them.
    pub quarter_turns: u32,
    pub mirrored: bool,
    /// Whether its roll has a film base to pick (a negative roll), asked for or already picked or skipped.
    #[uniffi(default = false)]
    pub has_base: bool,
    /// Where its whites stand, one choice for a roll as for a photo standing alone; none on a photo with no film.
    #[uniffi(default = None)]
    pub whites: Option<Whites>,
    /// Whether the lights those whites may stand on were read: a roll's, by its measure, a single photo's own.
    #[uniffi(default = false)]
    pub measured: bool,
    /// The stock its reference was laid for with no frame read and its name, which its Film setting shows; none where
    /// it has no such reference or names none.
    #[uniffi(default = None)]
    pub stock: Option<String>,
    #[uniffi(default = None)]
    pub stock_name: Option<String>,
    /// The film type its Film setting lists the stocks of: a digital photo's, or that of its reference laid with no frame read.
    #[uniffi(default = None)]
    pub laid_film: Option<Film>,
    /// Whether its frames read through the camera's colour matrix, offered on a colour negative's RAW; none elsewhere.
    #[uniffi(default = None)]
    pub matrix: Option<bool>,
    /// The window its lights and its automatic keys are read in, on the photo as shown; none on a photo no film holds.
    #[uniffi(default = None)]
    pub window: Option<Window>,
}

/// What a base pick would read: the bare film's colour as sRGB codes, red, green and blue; whether its disc holds film
/// unevenly; the disc's radius as a fraction of the photo's shown width.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct BaseProbe {
    pub swatch: Vec<u8>,
    pub uneven: bool,
    pub radius: f64,
}
