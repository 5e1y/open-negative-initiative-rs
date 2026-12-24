//! What the phone draws of the panel: its blocks, their controls and what each shows, as the bindings carry them.

use super::*;

/// Blocks the phone leaves to the desktop: those drawn on a plot, the curves, hues and saturation.
pub(crate) const LEFT: [&str; 3] = ["More Colour Settings", "Curves", "Levels"];

#[derive(uniffi::Record)]
pub struct Entry {
    pub key: Option<String>,
    pub name: String,
    pub group: String,
}

/// An automatic key: its automation's id, its name, whether the photo stands on what it laid, and whether that latch
/// differs from the one a fresh frame of the roll holds.
#[derive(uniffi::Record)]
pub struct Key {
    pub id: String,
    pub label: String,
    pub pressed: bool,
    pub departed: bool,
}

/// A hue a track or a knob is painted in, as the desktop's palette names it.
#[derive(uniffi::Enum, Clone, Copy)]
pub enum Ink {
    Red,
    Green,
    Blue,
    Cyan,
    Magenta,
    Yellow,
    White,
    Black,
}

impl From<oni_params::control::Hue> for Ink {
    fn from(h: oni_params::control::Hue) -> Ink {
        use oni_params::control::Hue;
        match h {
            Hue::Red => Ink::Red,
            Hue::Green => Ink::Green,
            Hue::Blue => Ink::Blue,
            Hue::Cyan => Ink::Cyan,
            Hue::Magenta => Ink::Magenta,
            Hue::Yellow => Ink::Yellow,
            Hue::White => Ink::White,
            Hue::Black => Ink::Black,
        }
    }
}

/// What lights a track, as the desktop's rail lays it: lit up to the knob, a hue up to it, two hues end to end, metal.
#[derive(uniffi::Enum)]
pub enum Lit {
    Level,
    Ramp { hue: Ink },
    Bipolar { low: Ink, high: Ink },
    Metal,
}

impl From<oni_params::control::Fill> for Lit {
    fn from(f: oni_params::control::Fill) -> Lit {
        use oni_params::control::Fill;
        match f {
            Fill::Level => Lit::Level,
            Fill::Ramp(h) => Lit::Ramp { hue: h.into() },
            Fill::Bipolar(low, high) => Lit::Bipolar { low: low.into(), high: high.into() },
            Fill::Metal => Lit::Metal,
        }
    }
}

/// A value as the screen sets it, in the app's language: the end of its axis it leans to, its sign and digits, its
/// unit's symbol apart and whether a space parts the two; the screen styles each piece and names nothing.
#[derive(uniffi::Record)]
pub struct Readout {
    pub lean: Option<String>,
    pub value: String,
    pub unit: String,
    pub spaced: bool,
    /// The longest of its sign and digits at the track's two ends and at its rest: the box the value keeps.
    pub widest: String,
    /// The value reads as its rest does.
    pub at_rest: bool,
}

impl Readout {
    /// Slider `k`'s readout of `stored` on `s` in `language`, beside its rest.
    pub(super) fn of(k: &oni_params::control::Slider, s: &PipelineSettings, stored: f32, rest: f32, language: oni_i18n::Language) -> Readout {
        Readout::by(k, s, stored, rest, |v| k.figure(v, None, language))
    }

    /// The same at one more place, as a slow, fine move shows it.
    pub(super) fn fine(k: &oni_params::control::Slider, s: &PipelineSettings, stored: f32, rest: f32, language: oni_i18n::Language) -> Readout {
        Readout::by(k, s, stored, rest, |v| k.figure_fine(v, None, language))
    }

    fn by(k: &oni_params::control::Slider, s: &PipelineSettings, stored: f32, rest: f32, figure: impl Fn(f32) -> oni_params::Figure) -> Readout {
        let (low, high) = k.travel(s);
        let (shown, rested) = (figure(stored), figure(rest));
        let widest = [figure(low).value, figure(high).value, rested.value.clone()].into_iter().max_by_key(|v| v.chars().count()).unwrap_or_default();
        let at_rest = shown == rested;
        Readout { lean: shown.lean.map(str::to_string), value: shown.value, unit: shown.unit.to_string(), spaced: shown.spaced, widest, at_rest }
    }
}

/// What an undo or a redo took back on the open photo: a control of the panel by its id and label, or, id none, the
/// step's own name where it moved none (a turn, a mirror, another photo's step).
#[derive(uniffi::Record, Debug, PartialEq)]
pub struct Change {
    pub id: Option<String>,
    pub label: String,
}

/// The step of the roll's Prepare that brings an idle control in: its film type, a flat-field, its measuring window.
#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrepareStep {
    Film,
    FlatField,
    Window,
}

impl From<oni_params::Unlock> for PrepareStep {
    fn from(u: oni_params::Unlock) -> PrepareStep {
        match u {
            oni_params::Unlock::FilmType => PrepareStep::Film,
            oni_params::Unlock::FlatField => PrepareStep::FlatField,
            oni_params::Unlock::Window => PrepareStep::Window,
        }
    }
}

/// Why a control stands idle, in the app's language, and the Prepare step that would bring it in, if one does.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct Idle {
    pub said: String,
    pub prepare: Option<PrepareStep>,
}

/// A tick of a ruler: where it stands from 0 to 1, whether on a whole value.
#[derive(uniffi::Record)]
pub struct Tick {
    pub at: f32,
    pub whole: bool,
}

/// One side of a square: where its value stands from 0 to 1, its zero in the middle, its two ends' hues, its ruler.
#[derive(uniffi::Record)]
pub struct Axis {
    pub label: String,
    pub at: f32,
    pub readout: Readout,
    pub low: Ink,
    pub high: Ink,
    pub ticks: Vec<Tick>,
}

/// Where key `key` lays a square's point, both from 0 to 1, and the key it departs `from`; none for the one at rest.
#[derive(uniffi::Record, Debug, PartialEq)]
pub struct Place {
    pub key: String,
    pub across: f32,
    pub up: f32,
    pub from: Option<String>,
}

#[derive(uniffi::Enum)]
pub enum Control {
    /// A value on its track: where it stands and where it rests, from 0 to 1, its notches there, its readout.
    Slider {
        id: String,
        label: String,
        position: f32,
        rest: f32,
        notches: Vec<f32>,
        readout: Readout,
        /// The readout at one more place, which a slow, fine move shows.
        fine: Readout,
        idle: bool,
        idle_reason: Option<Idle>,
        keys: Vec<Key>,
        lit: Lit,
        knob: Option<Ink>,
        /// On its rest or as the fresh frame holds it: `departed`'s contrary.
        at_rest: bool,
        departed: bool,
    },
    Choice {
        id: String,
        label: String,
        options: Vec<Entry>,
        chosen: Option<String>,
        idle: bool,
        idle_reason: Option<Idle>,
        at_rest: bool,
        departed: bool,
        /// A value the option lays moved by hand since: taking the option again would change the photo.
        retouched: bool,
    },
    Keys {
        id: String,
        label: String,
        keys: Vec<Key>,
        at_rest: bool,
        departed: bool,
    },
    /// Two values as one point on a square, the keys that lay it named beside it.
    Field {
        id: String,
        label: String,
        across: Axis,
        up: Axis,
        keys: Vec<Key>,
        at_rest: bool,
        departed: bool,
    },
}

/// A block of the panel: its tab, its name and that name in capitals, cased in the app's language; `roll` where its
/// controls are the roll's own (the Roll tab, the film's stock) rather than the photo's.
#[derive(uniffi::Record)]
pub struct Block {
    pub tab: String,
    pub name: String,
    pub caps: String,
    pub controls: Vec<Control>,
    #[uniffi(default = false)]
    pub roll: bool,
    /// Its controls frame the photo (the Crop tab's angle): the phone lays them with its turn, not as effects.
    #[uniffi(default = false)]
    pub frame: bool,
    /// The laboratory: a choice of recipes, then the amount of the one laid; a tool on the photo, not effects.
    #[uniffi(default = false)]
    pub laboratory: bool,
}
