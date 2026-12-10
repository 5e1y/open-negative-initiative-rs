//! Every value the panel draws: its label, travel, rest, readout and the store knob it moves, copied
//! from the Swift panes (`ColorPane`, `PrintPanel`, `SettingsPane`, `DetailsPane`, …).

use oni_core::knob::{CHROMA_FORCE_RANGE, SAUCE_RANGE};
use oni_settings::blocks::{Bloom, ChromaDenoise, Gains, Grain, Halation, PaperCorrection, Sharpen, Texture, Vignette};
use oni_settings::frame::FlatField;
use oni_settings::lens::LensCorrection;
use oni_settings::tone::{Print, color_density};
use oni_settings::VirtualFilm;
use crate::track::Bend;

mod block;
mod knob;
mod readout;

pub use block::Block;

pub use readout::{Axis, Readout, Unit, number};

/// One slider's value, its index the `field` the Slint `Store` passes back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Temperature,
    Tint,
    ColorDensity,
    Exposure,
    Highlights,
    Shadows,
    WhitePoint,
    BlackPoint,
    Contrast,
    Vignette,
    Chrome,
    DensityCeiling,
    Angle,
    SharpenAmount,
    SharpenRadius,
    SharpenHalo,
    ChromaAmount,
    ChromaRadius,
    Texture,
    PaperRed,
    PaperGreen,
    PaperBlue,
    GainRed,
    GainGreen,
    GainBlue,
    FlatAmount,
    FlatTemperature,
    FlatTint,
    GainTemperature,
    GainTint,
    RedWhitePoint,
    GreenWhitePoint,
    BlueWhitePoint,
    RedBlackPoint,
    GreenBlackPoint,
    BlueBlackPoint,
    GrainAmount,
    GrainSize,
    HalationAmount,
    HalationSize,
    Distortion,
    FringeRed,
    FringeBlue,
    LensVignetting,
    Bloom,
    RedMid,
    GreenMid,
    BlueMid,
    RedContrast,
    GreenContrast,
    BlueContrast,
    FilmExposure,
    /// Temperature and Tint read as an enlarger's C, M and Y, a choice of Settings.
    Cyan,
    Magenta,
    Yellow,
    /// The print's saturated colours eased toward a ceiling; its black risen and its white lowered.
    ColourCompression,
    BlackLift,
    WhiteLift,
    /// Secret Sauce: Lighting's tone curve on the window's shares before a paper prints them.
    Shoulder,
}

#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub label: &'static str,
    pub range: (f32, f32),
    /// How the track lays the range under the hand.
    pub bend: Bend,
    pub readout: Readout,
    /// The colour axis its track runs along, whose end the readout names before its number.
    pub axis: Option<Axis>,
    /// The track runs the other way: right lifts the black, the stored value falls.
    pub inverted: bool,
}

impl Field {
    pub const ALL: [Field; 59] = [
        Field::Temperature,
        Field::Tint,
        Field::ColorDensity,
        Field::Exposure,
        Field::Highlights,
        Field::Shadows,
        Field::WhitePoint,
        Field::BlackPoint,
        Field::Contrast,
        Field::Vignette,
        Field::Chrome,
        Field::DensityCeiling,
        Field::Angle,
        Field::SharpenAmount,
        Field::SharpenRadius,
        Field::SharpenHalo,
        Field::ChromaAmount,
        Field::ChromaRadius,
        Field::Texture,
        Field::PaperRed,
        Field::PaperGreen,
        Field::PaperBlue,
        Field::GainRed,
        Field::GainGreen,
        Field::GainBlue,
        Field::FlatAmount,
        Field::FlatTemperature,
        Field::FlatTint,
        Field::GainTemperature,
        Field::GainTint,
        Field::RedWhitePoint,
        Field::GreenWhitePoint,
        Field::BlueWhitePoint,
        Field::RedBlackPoint,
        Field::GreenBlackPoint,
        Field::BlueBlackPoint,
        Field::GrainAmount,
        Field::GrainSize,
        Field::HalationAmount,
        Field::HalationSize,
        Field::Distortion,
        Field::FringeRed,
        Field::FringeBlue,
        Field::LensVignetting,
        Field::Bloom,
        Field::RedMid,
        Field::GreenMid,
        Field::BlueMid,
        Field::RedContrast,
        Field::GreenContrast,
        Field::BlueContrast,
        Field::FilmExposure,
        Field::Cyan,
        Field::Magenta,
        Field::Yellow,
        Field::ColourCompression,
        Field::BlackLift,
        Field::WhiteLift,
        Field::Shoulder,
    ];

    pub fn index(self) -> i32 {
        Self::ALL.iter().position(|f| *f == self).unwrap_or(0) as i32
    }

    pub fn from_index(i: i32) -> Option<Field> {
        Self::ALL.get(usize::try_from(i).ok()?).copied()
    }

    pub fn block(self) -> Option<Block> {
        Block::ALL.into_iter().find(|b| b.fields().contains(&self))
    }

    /// Whether the panel shows this value for `settings`: a digital photo's film, its effects and its lens on it alone,
    /// no colour on black and white, so a block's reset and its key read only what it shows.
    pub fn shown_in(self, settings: &oni_settings::PipelineSettings) -> bool {
        use Field::*;
        let coloured = !settings.is_monochrome();
        match self {
            GrainAmount | GrainSize | HalationAmount | HalationSize | Bloom | Distortion | FringeRed | FringeBlue | LensVignetting | FilmExposure => settings.mode.is_digital(),
            GainTemperature | GainTint => settings.mode.is_slide(),
            GainRed | GainGreen | GainBlue => !settings.mode.is_slide(),
            Temperature | Tint | Cyan | Magenta | Yellow | ColorDensity | Chrome | ChromaAmount | ChromaRadius | FlatTemperature | FlatTint => coloured,
            RedWhitePoint | RedBlackPoint | RedMid | RedContrast | GreenWhitePoint | GreenBlackPoint | GreenMid | GreenContrast => coloured,
            BlueWhitePoint | BlueBlackPoint | BlueMid | BlueContrast => coloured,
            _ => true,
        }
    }

    /// The panel's spec for this value on a mosaic colour negative, the only mode the shell opens.
    pub fn spec(self) -> Spec {
        let s = |label, range, readout| Spec { label, range, bend: Bend::Even, readout, axis: None, inverted: false };
        let warmth = |spec: Spec| Spec { axis: Some(Axis::Warmth), ..spec };
        let tint = |spec: Spec| Spec { axis: Some(Axis::Tint), ..spec };
        let black = |label, range| Spec { inverted: true, ..s(label, range, Readout::SignedPercent) };
        match self {
            // The print filters' gap in stops: red against blue, then magenta against green.
            Field::Temperature => warmth(s(oni_i18n::marked("Temperature"), Print::TEMPERATURE_RANGE, Readout::Stops)),
            Field::Tint => tint(s(oni_i18n::marked("Tint"), Print::TINT_RANGE, Readout::Stops)),
            Field::ColorDensity => s("Saturation", color_density::RANGE, Readout::SignedPercent),
            Field::Exposure => s(oni_i18n::marked("Exposure"), Print::EXPOSURE_RANGE, Readout::Stops),
            Field::Highlights => s(oni_i18n::marked("Highlights"), Print::QUARTER_RANGE, Readout::SignedPercent),
            Field::Shadows => s(oni_i18n::marked("Shadows"), Print::QUARTER_RANGE, Readout::SignedPercent),
            Field::WhitePoint => s(oni_i18n::marked("White point"), Print::POINT_RANGE, Readout::SignedPercent),
            Field::BlackPoint => black(oni_i18n::marked("Black point"), Print::POINT_RANGE),
            Field::Contrast => s(oni_i18n::marked("Contrast"), Print::CONTRAST_RANGE, Readout::SignedPercent),
            Field::Vignette => s("Vignette", Vignette::RANGE, Readout::Stops),
            Field::Chrome => s("Chrome", SAUCE_RANGE, Readout::Percent),
            Field::DensityCeiling => {
                let range = oni_settings::axis::density_axis::mosaic_range();
                s(oni_i18n::marked("Ceiling"), (*range.start(), *range.end()), Readout::Ceiling)
            }
            Field::Angle => s(oni_i18n::marked("Angle"), oni_settings::frame::Geometry::ANGLE_RANGE, Readout::Degrees),
            Field::SharpenAmount => s(oni_i18n::marked("Amount"), Sharpen::AMOUNT_RANGE, Readout::Times),
            Field::SharpenRadius => Spec {
                bend: Bend::Centre(Sharpen::RADIUS_ANCHOR),
                ..s(oni_i18n::marked("Radius"), Sharpen::radius_range(), Readout::Pixels)
            },
            Field::SharpenHalo => s(oni_i18n::marked("Halo suppression"), Sharpen::HALO_RANGE, Readout::Percent),
            Field::ChromaAmount => s(oni_i18n::marked("Amount"), CHROMA_FORCE_RANGE, Readout::Percent),
            Field::ChromaRadius => s(oni_i18n::marked("Radius"), ChromaDenoise::RADIUS_RANGE, Readout::Pixels),
            Field::Texture => s("Texture", Texture::RANGE, Readout::SignedTimes),
            // `GainPanel` titled by its channel alone, as the Paper Correction block names them.
            Field::PaperRed => s(oni_i18n::marked("Red"), PaperCorrection::RANGE, Readout::Stops),
            Field::PaperGreen => s("Green", PaperCorrection::RANGE, Readout::Stops),
            Field::PaperBlue => s(oni_i18n::marked("Blue"), PaperCorrection::RANGE, Readout::Stops),
            // `GainPanel`'s rows, named by the ends the mode gives them, which the panel lays.
            Field::GainRed => s(oni_i18n::marked("Red"), Gains::RANGE, Readout::Stops),
            Field::GainGreen => s("Green", Gains::RANGE, Readout::Stops),
            Field::GainBlue => s(oni_i18n::marked("Blue"), Gains::RANGE, Readout::Stops),
            Field::GainTemperature => s(oni_i18n::marked("Temperature"), Gains::RANGE, Readout::Stops),
            Field::GainTint => s(oni_i18n::marked("Tint"), Gains::RANGE, Readout::Stops),
            Field::FlatAmount => s(oni_i18n::marked("Amount"), FlatField::AMOUNT_RANGE, Readout::Percent),
            Field::FlatTemperature => warmth(s(oni_i18n::marked("Temperature"), FlatField::COLOUR_RANGE, Readout::SignedPercent)),
            Field::FlatTint => tint(s(oni_i18n::marked("Tint"), FlatField::COLOUR_RANGE, Readout::SignedPercent)),
            // Each channel's own points, read as Lighting's.
            Field::RedWhitePoint => s(oni_i18n::marked("Red white point"), Print::CHANNEL_WHITE_RANGE, Readout::SignedPercent),
            Field::GreenWhitePoint => s(oni_i18n::marked("Green white point"), Print::CHANNEL_WHITE_RANGE, Readout::SignedPercent),
            Field::BlueWhitePoint => s(oni_i18n::marked("Blue white point"), Print::CHANNEL_WHITE_RANGE, Readout::SignedPercent),
            Field::RedBlackPoint => black(oni_i18n::marked("Red black point"), Print::CHANNEL_BLACK_RANGE),
            Field::GreenBlackPoint => black(oni_i18n::marked("Green black point"), Print::CHANNEL_BLACK_RANGE),
            Field::BlueBlackPoint => black(oni_i18n::marked("Blue black point"), Print::CHANNEL_BLACK_RANGE),
            // Each channel's own mids and contrast, read as Lighting's.
            Field::RedMid => s(oni_i18n::marked("Red mid"), Print::ZONE_RANGE, Readout::SignedPercent),
            Field::GreenMid => s(oni_i18n::marked("Green mid"), Print::ZONE_RANGE, Readout::SignedPercent),
            Field::BlueMid => s(oni_i18n::marked("Blue mid"), Print::ZONE_RANGE, Readout::SignedPercent),
            Field::RedContrast => s(oni_i18n::marked("Red contrast"), Print::CHANNEL_CONTRAST_RANGE, Readout::SignedPercent),
            Field::GreenContrast => s(oni_i18n::marked("Green contrast"), Print::CHANNEL_CONTRAST_RANGE, Readout::SignedPercent),
            Field::BlueContrast => s(oni_i18n::marked("Blue contrast"), Print::CHANNEL_CONTRAST_RANGE, Readout::SignedPercent),
            Field::GrainAmount => s("Grain", Grain::AMOUNT_RANGE, Readout::Percent),
            // A grain's width on the film, which `readout_on` writes in the photo's own pixels.
            Field::GrainSize => s(oni_i18n::marked("Grain size"), Grain::SIZE_RANGE, Readout::Microns),
            // The grain's colour line, its saturation at the picture's black and at its white.
            Field::HalationAmount => s("Halation", Halation::AMOUNT_RANGE, Readout::Percent),
            Field::HalationSize => s(oni_i18n::marked("Halation size"), Halation::SIZE_RANGE, Readout::Microns),
            // Stops the threshold is lowered by: right, the dimmer light glows too.
            Field::Bloom => s("Bloom", Bloom::RANGE, Readout::FineMicrons),
            // A lens's corrections, each a share of its slider's reach.
            Field::Distortion => s(oni_i18n::marked("Distortion"), LensCorrection::RANGE, Readout::SignedWhole),
            Field::FringeRed => s(oni_i18n::marked("Red fringe"), LensCorrection::RANGE, Readout::SignedWhole),
            Field::FringeBlue => s(oni_i18n::marked("Blue fringe"), LensCorrection::RANGE, Readout::SignedWhole),
            Field::LensVignetting => s(oni_i18n::marked("Vignetting"), LensCorrection::RANGE, Readout::SignedWhole),
            // The stops of light a virtual film takes over the scene's own.
            Field::FilmExposure => s(oni_i18n::marked("Shooting exposure"), VirtualFilm::EXPOSURE_RANGE, Readout::Stops),
            // Each band's filter on the negative, in stops either way: C on red's band, M on green's, Y on blue's.
            Field::Cyan => s(oni_i18n::marked("C"), Print::FILTER_RANGE, Readout::Stops),
            Field::Magenta => s(oni_i18n::marked("M"), Print::FILTER_RANGE, Readout::Stops),
            Field::Yellow => s(oni_i18n::marked("Y"), Print::FILTER_RANGE, Readout::Stops),
            // How hard the saturated colours are eased, 0 none; the luminance the black rises to and the white falls by.
            Field::ColourCompression => s(oni_i18n::marked("Colour compression"), Print::COMPRESSION_RANGE, Readout::Decimal),
            Field::BlackLift => s(oni_i18n::marked("Black lift"), Print::BLACK_LIFT_RANGE, Readout::FinePercent),
            Field::WhiteLift => s(oni_i18n::marked("White lift"), Print::WHITE_LIFT_RANGE, Readout::Percent),
            Field::Shoulder => s(oni_i18n::marked("Secret Sauce"), Print::SHOULDER_RANGE, Readout::SignedWhole),
        }
    }

    /// The value's one rest on this frame: where its track's tick stands, where a double click lands
    /// and what its block's reset writes, the frame's import state in its own mode and decode.
    pub fn base(self, settings: &oni_settings::PipelineSettings) -> f32 {
        self.base_under(settings, oni_core::auto::Modes::current())
    }

    /// `base` under the automatic modes `modes`: the filters rest where they lay them, White point, Temperature and Tint centred.
    pub fn base_under(self, settings: &oni_settings::PipelineSettings, modes: oni_core::auto::Modes) -> f32 {
        let bare = oni_settings::PipelineSettings::rest(settings.mode, settings.decoded_from_mosaic);
        let centred = matches!(self, Field::WhitePoint | Field::Temperature | Field::Tint);
        let mut rest = if centred { bare } else { oni_core::auto::Found::kept(settings, modes).laid(&bare) };
        if self.block() == Some(Block::SourceBalance) {
            // `restingGains`: a measured roll rests on its window's stops, a slide on its own measure's, a
            // digital photo on its film's reference.
            let film = settings.film().map(|f| f.stock.reference().stops);
            let stops = settings.roll_reference.as_ref().map(|r| r.stops).or(settings.measured_gains).or(film).unwrap_or([0.0; 3]);
            rest = settings.clone();
            rest.gains.stops = stops;
        }
        // Colour compression rests on its paper's own.
        if self == Field::ColourCompression {
            rest.print_paper = settings.print_paper;
        }
        // A digital photo's film effects rest where its own film lays them.
        if let Some(film) = settings.film().filter(|_| self.block() == Some(Block::Film)) {
            rest = rest.picking(film.stock);
        }
        self.knob().get(&rest)
    }

    /// The values this field notches on these settings, lowest first: a digital photo's film effects and its
    /// shooting exposure, so each scan a notch lays can be made before the hand asks for it; none elsewhere.
    pub fn levels(self, settings: &oni_settings::PipelineSettings) -> Option<Vec<f32>> {
        use oni_settings::effect_levels as l;
        let film = settings.film()?;
        Some(match self {
            Field::GrainAmount => l::GRAIN_AMOUNT.to_vec(),
            Field::GrainSize => l::GRAIN_SIZE.to_vec(),
            Field::HalationAmount => l::HALATION_AMOUNT.to_vec(),
            Field::HalationSize => l::HALATION_SIZE.to_vec(),
            Field::Bloom => l::bloom(film.stock).to_vec(),
            Field::FilmExposure => l::exposure(),
            _ => return None,
        })
    }

    /// The name of the `rank`th of this field's levels on these settings, which its readout writes after its number.
    pub fn level_name(self, settings: &oni_settings::PipelineSettings, rank: usize) -> Option<String> {
        use oni_i18n::{marked, tr};
        let sheeted = settings.film().is_some_and(|f| f.stock.effects().bloom.size > 0.0);
        let names: &[&str] = match self {
            Field::GrainAmount => &[marked("No grain"), marked("Very light"), marked("Light"), marked("Medium"), marked("Strong"), marked("Very strong")],
            Field::GrainSize => &[marked("Very fine"), marked("Fine"), marked("Medium"), marked("Coarse"), marked("Very coarse")],
            Field::HalationAmount => &[marked("No halation"), marked("Low"), marked("Moderate"), marked("High")],
            Field::HalationSize => &[marked("Narrow"), marked("Average"), marked("Wide")],
            Field::Bloom if sheeted => &[marked("No bloom"), marked("Data sheet"), marked("Data sheet ×1.5"), marked("Data sheet ×2")],
            Field::Bloom => &[marked("No bloom"), marked("Fine, no data sheet"), marked("Medium, no data sheet"), marked("Wide, no data sheet")],
            _ => return None,
        };
        names.get(rank).map(|n| tr(n).to_string())
    }

    /// What the track shows for a stored value: flipped where the track runs the other way.
    pub fn shown(self, stored: f32) -> f32 {
        if self.spec().inverted { -stored } else { stored }
    }

    /// The readout of a stored value, in the sense the slider shows it, after the end of its colour
    /// axis it leans to.
    pub fn readout(self, stored: f32) -> String {
        self.readout_on(stored, None)
    }

    /// `readout` on a photo whose scan's long side is `long` full-resolution pixels, once known.
    pub fn readout_on(self, stored: f32, long: Option<f64>) -> String {
        let (readout, figure) = self.figure(stored, long);
        readout.along(self.spec().axis, figure)
    }

    /// The readout of stored values from `low` to `high` in the sense the slider shows them, as the
    /// frames shown together span them.
    pub fn span_readout(self, low: f32, high: f32) -> String {
        self.span_readout_on(low, high, None)
    }

    /// `span_readout` on a photo whose scan's long side is `long` full-resolution pixels, once known.
    pub fn span_readout_on(self, low: f32, high: f32, long: Option<f64>) -> String {
        let ((readout, a), (_, b)) = (self.figure(low, long), self.figure(high, long));
        readout.span(self.spec().axis, a.min(b), a.max(b))
    }

    /// How the readout writes `stored` and the figure it writes, in the shown sense: Grain size in pixels of a
    /// scan whose long side is `long` pixels, so its readout follows the photo's resolution, on the film
    /// while none is known.
    pub fn figure(self, stored: f32, long: Option<f64>) -> (Readout, f32) {
        match (self, long) {
            (Field::GrainSize, Some(long)) => (Readout::Pixels, Grain::pixels(stored, long) as f32),
            _ => (self.spec().readout, self.shown(stored)),
        }
    }

    /// The value, in the shown sense, whose readout writes `figure` on a scan whose long side is `long` pixels.
    pub fn unfigured(self, figure: f32, long: Option<f64>) -> f32 {
        match (self, long) {
            (Field::GrainSize, Some(long)) => Grain::microns(f64::from(figure), long),
            _ => figure,
        }
    }

    /// The travel the track lays on these settings: the knob's own range.
    pub fn travel(self, settings: &oni_settings::PipelineSettings) -> (f32, f32) {
        self.knob().range(settings).unwrap_or(self.spec().range)
    }

    /// The range the track spans, in the shown sense.
    pub fn track(self) -> (f32, f32) {
        let spec = self.spec();
        if spec.inverted { (-spec.range.1, -spec.range.0) } else { spec.range }
    }
}

#[cfg(test)]
mod tests;
