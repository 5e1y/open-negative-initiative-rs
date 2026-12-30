//! The one way the app writes a value on screen: a true minus, a plus where the value is signed, no
//! sign on what rounds to zero, and its unit after it, `%`, `°` and `×` set against the digits.

use oni_core::knob::Knob;
use oni_i18n::{Language, tr};

/// What a readout's number counts, written after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Bare,
    Percent,
    Stops,
    Degrees,
    Times,
    Pixels,
    Microns,
}

impl Unit {
    /// Its symbol, apart from the number: none for a bare value.
    pub fn symbol(self) -> &'static str {
        match self {
            Unit::Bare => "",
            Unit::Percent => "%",
            Unit::Stops => "EV",
            Unit::Degrees => "°",
            Unit::Times => "×",
            Unit::Pixels => "px",
            Unit::Microns => "µm",
        }
    }

    /// Whether `language` parts it from the number with a space: a word-like unit always, a percent in French and
    /// Spanish as their typography sets it, a degree and a factor never.
    pub fn spaced(self, language: Language) -> bool {
        match self {
            Unit::Stops | Unit::Pixels | Unit::Microns => true,
            Unit::Percent => language != Language::English,
            Unit::Bare | Unit::Degrees | Unit::Times => false,
        }
    }
}

/// What a slider's value is, which settles the units its readout may write: a stop counts light, which a balance
/// between channels, holding their mean, never moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quantity {
    /// Light, a channel's or the whole photo's, in stops.
    Light,
    /// One channel against another, their mean held.
    Balance,
    /// A share, a strength or a point on a scale of the app's own.
    Amount,
    Angle,
    Factor,
    /// A width on the film or the scan.
    Length,
}

impl Quantity {
    /// What `knob`'s value is.
    pub fn of(knob: Knob) -> Quantity {
        match knob {
            Knob::Gain(_) | Knob::Exposure | Knob::Filtration(_) | Knob::Paper(_) | Knob::Vignette | Knob::FilmExposure => Quantity::Light,
            Knob::GainTemperature | Knob::GainTint | Knob::Temperature | Knob::Tint | Knob::FlatFieldTemperature | Knob::FlatFieldTint => {
                Quantity::Balance
            }
            Knob::Angle => Quantity::Angle,
            Knob::SharpenAmount | Knob::Texture => Quantity::Factor,
            Knob::SharpenRadius | Knob::ChromaRadius | Knob::GrainSize | Knob::HalationSize | Knob::Bloom => Quantity::Length,
            Knob::DensityCeiling
            | Knob::Level(..)
            | Knob::Stretch(_)
            | Knob::ColourSauce
            | Knob::HueBands
            | Knob::HyperTone
            | Knob::Shoulder
            | Knob::ColourCompression
            | Knob::BlackLift
            | Knob::WhiteLift
            | Knob::Contrast
            | Knob::Shadows
            | Knob::Highlights
            | Knob::BlackPoint
            | Knob::WhitePoint
            | Knob::ChannelWhite(_)
            | Knob::ChannelBlack(_)
            | Knob::ChannelMid(_)
            | Knob::ChannelContrast(_)
            | Knob::Density
            | Knob::SharpenHalo
            | Knob::ChromaForce
            | Knob::Chrome
            | Knob::FlatFieldAmount
            | Knob::GrainAmount
            | Knob::Rescue
            | Knob::VignetteReach
            | Knob::HalationAmount
            | Knob::LensDistortion
            | Knob::LensRed
            | Knob::LensBlue
            | Knob::LensVignetting => Quantity::Amount,
        }
    }

    /// Whether a readout of it may write `unit`.
    pub fn allows(self, unit: Unit) -> bool {
        match self {
            Quantity::Light => unit == Unit::Stops,
            Quantity::Balance | Quantity::Amount => matches!(unit, Unit::Bare | Unit::Percent),
            Quantity::Angle => unit == Unit::Degrees,
            Quantity::Factor => unit == Unit::Times,
            Quantity::Length => matches!(unit, Unit::Pixels | Unit::Microns),
        }
    }
}

/// A readout set apart for a screen: the end of its axis it leans to, its sign and digits in its language's decimal
/// mark, its unit's symbol and whether a space parts the two, so a screen styles each piece and joins nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Figure {
    pub lean: Option<&'static str>,
    pub value: String,
    pub unit: &'static str,
    pub spaced: bool,
}

impl Figure {
    /// The figure as one text, its lean left out.
    pub fn joined(&self) -> String {
        let space = if self.spaced { " " } else { "" };
        format!("{}{space}{}", self.value, self.unit)
    }
}

/// `value` at `places` decimals in `unit`, in `language`: U+2212 before a negative, `+` before a positive when
/// `signed`, nothing before what rounds to zero, so a value at rest never reads "−0".
pub fn figure(value: f64, places: usize, signed: bool, unit: Unit, language: Language) -> Figure {
    let digits = format!("{:.*}", places, value.abs());
    let sign = if digits.bytes().all(|b| b == b'0' || b == b'.') {
        ""
    } else if value < 0.0 {
        "\u{2212}"
    } else if signed {
        "+"
    } else {
        ""
    };
    let mark = if language == Language::English { "." } else { "," };
    Figure { lean: None, value: format!("{sign}{}", digits.replace('.', mark)), unit: unit.symbol(), spaced: unit.spaced(language) }
}

/// `figure` as the desktop writes it, in English digits.
pub fn number(value: f64, places: usize, signed: bool, unit: Unit) -> String {
    figure(value, places, signed, unit, Language::English).joined()
}

/// The colour axis a slider's track runs along: its ends say which way a value leans, which the
/// number's own unit, stops or percent, leaves a photographer to guess.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// Blue to yellow, cool to warm.
    Warmth,
    /// Green to magenta.
    Tint,
}

impl Axis {
    /// `text`, a signed readout, after the end its sign leans to; unsigned, at rest, it stands alone.
    /// The word goes first, so the number holds its place at the readout's right edge.
    pub fn named(self, text: String) -> String {
        match self.leaning(&text) {
            Some(end) => format!("{} {text}", tr(end)),
            None => text,
        }
    }

    /// The end, untranslated, a signed readout `text` leans to; none unsigned.
    fn leaning(self, text: &str) -> Option<&'static str> {
        let (low, high) = match self {
            Axis::Warmth => (oni_i18n::marked("Cool"), oni_i18n::marked("Warm")),
            Axis::Tint => (oni_i18n::marked("Green"), oni_i18n::marked("Magenta")),
        };
        match text.chars().next() {
            Some('+') => Some(high),
            Some('\u{2212}') => Some(low),
            _ => None,
        }
    }

    /// `figure` with the end it leans to, in `language`.
    pub fn leant(self, figure: Figure, language: Language) -> Figure {
        let lean = self.leaning(&figure.value).map(|end| oni_i18n::translated(language, end, None).unwrap_or(end));
        Figure { lean, ..figure }
    }
}

/// How a slider writes its stored value, each through `number`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Readout {
    /// Stops, signed, two places.
    Stops,
    /// The value times 100, in percent, signed.
    SignedPercent,
    /// The value times 100, in percent.
    Percent,
    /// The value times 100, in percent, one place.
    FinePercent,
    /// Two places, bare.
    Decimal,
    /// Two places, bare and signed: a balance between channels, whose axis names its ends.
    SignedDecimal,
    /// Three places.
    Ceiling,
    /// Degrees, signed, two places.
    Degrees,
    /// A factor, two places.
    Times,
    /// A factor, signed, two places.
    SignedTimes,
    /// Pixels, one place.
    Pixels,
    /// Micrometres, whole.
    Microns,
    /// Micrometres, one place.
    FineMicrons,
    /// Signed and whole: DNG's tint, a lens correction's share.
    SignedWhole,
}

impl Readout {
    /// The number `format` writes for `v`, before its rounding: a percent's is a hundred times it.
    pub fn scaled(self, v: f32) -> f64 {
        let v = f64::from(v);
        match self {
            Readout::SignedPercent | Readout::Percent | Readout::FinePercent => v * 100.0,
            _ => v,
        }
    }

    /// `format`, after the end of `axis` the value leans to.
    pub fn along(self, axis: Option<Axis>, v: f32) -> String {
        let text = self.format(v);
        match axis {
            Some(axis) => axis.named(text),
            None => text,
        }
    }

    pub fn format(self, v: f32) -> String {
        self.figure(v, Language::English).joined()
    }

    /// `format` set apart in `language`.
    pub fn figure(self, v: f32, language: Language) -> Figure {
        let (places, signed, unit) = self.shape();
        figure(self.scaled(v), places, signed, unit, language)
    }

    /// `figure` at `extra` more places, as a slow hand reads it.
    pub fn figure_finer(self, v: f32, extra: usize, language: Language) -> Figure {
        let (places, signed, unit) = self.shape();
        figure(self.scaled(v), places + extra, signed, unit, language)
    }

    /// What its number counts.
    pub fn unit(self) -> Unit {
        self.shape().2
    }

    /// The places after the point `format` writes.
    pub fn places(self) -> usize {
        self.shape().0
    }

    /// The places, the sign and the unit `format` writes.
    fn shape(self) -> (usize, bool, Unit) {
        match self {
            Readout::Stops => (2, true, Unit::Stops),
            Readout::SignedPercent => (0, true, Unit::Percent),
            Readout::Percent => (0, false, Unit::Percent),
            Readout::FinePercent => (1, false, Unit::Percent),
            Readout::Decimal => (2, false, Unit::Bare),
            Readout::SignedDecimal => (2, true, Unit::Bare),
            Readout::Ceiling => (3, false, Unit::Bare),
            Readout::Degrees => (2, true, Unit::Degrees),
            Readout::Times => (2, false, Unit::Times),
            Readout::SignedTimes => (2, true, Unit::Times),
            Readout::Pixels => (1, false, Unit::Pixels),
            Readout::Microns => (0, false, Unit::Microns),
            Readout::FineMicrons => (1, false, Unit::Microns),
            Readout::SignedWhole => (0, true, Unit::Bare),
        }
    }
}
