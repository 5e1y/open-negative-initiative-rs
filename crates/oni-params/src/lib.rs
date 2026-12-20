//! Every parameter of the editor as one module: what it applies, the control that sets it, the stage of the render it
//! acts in, its rest and the automations it carries, each reading a stage of its own. A panel lays itself from here.

pub mod automation;
pub mod control;
pub mod curves;
pub mod formula;
pub mod levels;
pub mod mixer;
pub mod readout;
mod registry;
pub mod rest;
pub mod shown;
pub mod stage;
pub mod typed;

pub use automation::{Automation, Eyes, Finding, Opening};
pub use control::{Bend, Choice, Control, Drawing, Drawn, Entry, Slider, Switch};
pub use formula::Formula;
pub use readout::{Axis, Figure, Quantity, Readout, Unit};
pub use registry::{CURVES, FILTRATION, LEVELS, SATURATION, STRETCH};
pub use rest::Rest;
pub use shown::Shown;
pub use stage::Stage;

use oni_core::auto::Modes;
use oni_core::{Command, Each};
use oni_settings::PipelineSettings;
use std::sync::LazyLock;

/// The panel's tabs, in their order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tab {
    Roll,
    Crop,
    Colour,
    Details,
    Dedust,
}

impl Tab {
    pub const ALL: [Tab; 5] = [Tab::Roll, Tab::Crop, Tab::Colour, Tab::Details, Tab::Dedust];

    pub fn name(self) -> &'static str {
        match self {
            Tab::Roll => oni_i18n::marked("Roll"),
            Tab::Crop => oni_i18n::marked("Crop"),
            Tab::Colour => oni_i18n::marked("Colour"),
            Tab::Details => oni_i18n::marked("Details"),
            Tab::Dedust => oni_i18n::marked("De-dust"),
        }
    }

    /// The name its tab shows on `s`: a digital photo has no roll of film, its first pane holding where it came from.
    pub fn label_on(self, s: &PipelineSettings) -> &'static str {
        match self {
            Tab::Roll if s.mode.is_digital() => oni_i18n::marked("Source"),
            tab => tab.name(),
        }
    }

    /// A canvas tool's pane, opened from its key in the bar and left by Done or Cancel.
    pub fn is_tool(self) -> bool {
        matches!(self, Tab::Crop | Tab::Dedust)
    }
}

/// What a parameter's showing reads beside the photo's settings: the choices Settings holds, and what its decode found.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Prefs {
    /// Temperature and Tint read as an enlarger's C, M and Y.
    pub enlarger: bool,
    /// The film base picker's radius, in pixels of the measuring copy's long side.
    pub base_radius: f64,
    /// The De-dust brush's radius, in full-resolution pixels of the scan.
    pub brush: f64,
    /// The open photo's file names no colour profile, `Some(true)` where it is grey; none until its decode lands.
    pub undeclared: Option<bool>,
    /// The canvas and the export proof the picture on a paper's profile.
    pub proofing_paper: bool,
}

/// One parameter, whole.
pub struct Param {
    /// Stable key, never shown.
    pub id: &'static str,
    /// English; the screen translates it.
    pub label: &'static str,
    /// The label where the photo's mode turns a gain's sense, a negative's: its ends swap.
    pub turned: Option<&'static str>,
    pub tab: Tab,
    /// The block it is laid in, English.
    pub block: &'static str,
    pub formula: Formula,
    pub control: Control,
    /// The stage of the render it acts in.
    pub stage: Stage,
    pub automations: Vec<Box<dyn Automation>>,
    /// Whether the panel shows it on this photo.
    pub shown: fn(&PipelineSettings, Prefs) -> bool,
    /// What its block's reset takes away besides its value: the texture it applies, picked elsewhere.
    pub clears: Option<fn(&mut PipelineSettings)>,
    /// What the panel says under it on the photo: a value its control leaves out, kept in sight.
    pub told: Option<fn(&PipelineSettings) -> Option<String>>,
    /// Whether the render leaves it out on the photo: shown out of reach, its value kept.
    pub idle: fn(&PipelineSettings) -> bool,
    /// Why the render leaves it out on the photo, and what would bring it in; read where `idle` holds.
    pub why: fn(&PipelineSettings) -> Option<Why>,
}

/// Why a parameter stands idle, in English the screen translates (`oni_i18n::marked`), and what would bring it in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Why {
    pub said: &'static str,
    pub unlocks: Option<Unlock>,
}

/// What changes the photo so an idle parameter acts: its film type, a flat-field taken, a measuring window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unlock {
    FilmType,
    FlatField,
    Window,
}

impl Param {
    /// The label the panel shows on `s`, its ends in the order the hand reaches them.
    pub fn label_on(&self, s: &PipelineSettings) -> &'static str {
        self.turned.filter(|_| s.mode.inverts_gain_sense()).unwrap_or(self.label)
    }

    /// What its track shows on `s`: a bipolar one's hues swapped where its label turns, each under the end it names.
    pub fn lit_on(&self, s: &PipelineSettings) -> control::Fill {
        match self.slider().map_or(control::Fill::Level, Slider::lit) {
            control::Fill::Bipolar(low, high) if self.turned.is_some() && s.mode.inverts_gain_sense() => control::Fill::Bipolar(high, low),
            fill => fill,
        }
    }

    pub fn slider(&self) -> Option<&Slider> {
        match &self.control {
            Control::Slider(s) => Some(s),
            _ => None,
        }
    }

    pub fn switch(&self) -> Option<&Switch> {
        match &self.control {
            Control::Switch(w) => Some(w),
            _ => None,
        }
    }

    pub fn drawn(&self) -> Option<&Drawn> {
        match &self.control {
            Control::Drawn(d) => Some(d),
            _ => None,
        }
    }

    /// Whether the photo's value stands off its rest: a slider's knob, a drawn plot's values.
    pub fn moved(&self, s: &PipelineSettings, modes: Modes) -> bool {
        match &self.control {
            Control::Slider(k) => self.rest(s, modes).is_some_and(|r| (k.knob.get(s) - r).abs() > 1e-6),
            Control::Drawn(d) => (d.moved)(s),
            Control::Switch(w) => (w.on)(s) != (w.rest)(s),
            // A choice its block clears stands off its rest where the photo chose another option.
            Control::Choice(c) => self.clears.is_some_and(|clear| {
                let mut rest = s.clone();
                clear(&mut rest);
                (c.chosen)(&rest) != (c.chosen)(s)
            }),
            _ => false,
        }
    }

    /// Whether the photo `s` stands off `rest`, what its block's reset writes: its value, or what that reset clears.
    pub fn off(&self, s: &PipelineSettings, rest: &PipelineSettings) -> bool {
        let cleared = |clear: fn(&mut PipelineSettings)| {
            let mut c = s.clone();
            clear(&mut c);
            c != *s
        };
        match &self.control {
            Control::Slider(k) => (k.knob.get(s) - k.knob.get(rest)).abs() > 1e-6 || self.clears.is_some_and(cleared),
            Control::Drawn(d) => (d.moved)(s),
            Control::Switch(w) => (w.on)(s) != (w.on)(rest),
            Control::Choice(c) => (c.chosen)(s) != (c.chosen)(rest),
            Control::Keys => false,
        }
    }

    pub fn choice(&self) -> Option<&Choice> {
        match &self.control {
            Control::Choice(c) => Some(c),
            _ => None,
        }
    }

    /// A slider's rest on the photo under the automatic modes `modes`.
    pub fn rest(&self, s: &PipelineSettings, modes: Modes) -> Option<f32> {
        self.slider().map(|k| k.rest.of(k.knob, s, modes))
    }

    /// `s` with this control alone at rest, none where it already stands there: a slider on the rest its double tap
    /// lays, a switch on its rest, a choice on the option the imported photo stands on, a choice having no rest of its own.
    pub fn rested(&self, s: &PipelineSettings) -> Option<PipelineSettings> {
        let rested = match &self.control {
            Control::Slider(k) => k.knob.set(s, k.rest.of(k.knob, s, Modes::current())),
            Control::Switch(w) => (w.set)(s, (w.rest)(s)),
            Control::Choice(c) => (c.choose)(s, (c.chosen)(&oni_core::compare::reference(s))),
            Control::Keys | Control::Drawn(_) => return None,
        };
        (rested != *s).then_some(rested)
    }

    /// A double click's rest of its slider on every frame it reaches, each laid on its own rest under `modes`.
    pub fn resting(&'static self, modes: Modes) -> Option<Command> {
        let k = self.slider()?;
        Some(Command::Each(Each::new(move |_, s| k.knob.set(s, k.rest.of(k.knob, s, modes)))))
    }
}

static PARAMS: LazyLock<Vec<Param>> = LazyLock::new(registry::all);

/// Every parameter, in the panel's order.
pub fn all() -> &'static [Param] {
    &PARAMS
}

/// Every automation of every parameter, in the registry's order.
pub fn automations() -> impl Iterator<Item = &'static dyn Automation> {
    all().iter().flat_map(|p| p.automations.iter().map(|a| a.as_ref()))
}

pub fn get(id: &str) -> Option<&'static Param> {
    all().iter().find(|p| p.id == id)
}

/// The blocks that open folded, their settings one disclosure deeper until the hand opens them.
pub const FOLDED: [&str; 10] = [
    oni_i18n::marked("More Colour Settings"),
    "Flat-Field",
    oni_i18n::marked("Filtration"),
    "Highlight Detail",
    oni_i18n::marked("Camera Matrix"),
    oni_i18n::marked("Scan Profile"),
    registry::LEVELS,
    registry::CURVES,
    registry::MIXER,
    registry::SATURATION,
];

/// The blocks whose head holds no Reset key: their values come back one at a time, or with the photo's own Reset.
pub const UNRESET: [&str; 2] = [oni_i18n::marked("Tone"), oni_i18n::marked("Straighten")];

/// The blocks of `tab`, in the panel's order, the drawn editors last.
pub fn blocks(tab: Tab) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    let (drawn, laid): (Vec<&Param>, Vec<&Param>) = all().iter().filter(|p| p.tab == tab).partition(|p| p.drawn().is_some());
    for block in laid.iter().map(|p| p.block).chain(drawn.iter().map(|p| p.block)) {
        if !out.contains(&block) {
            out.push(block);
        }
    }
    out
}

/// The parameters of `block` in `tab`, in its order.
pub fn in_block(tab: Tab, block: &str) -> impl Iterator<Item = &'static Param> {
    all().iter().filter(move |p| p.tab == tab && p.block == block)
}

#[cfg(test)]
mod tests;
