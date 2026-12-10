//! Every parameter of the editor as one module: what it applies, the control that sets it, the stage of the render it
//! acts in, its rest and the automations it carries, each reading a stage of its own. A panel lays itself from here.

pub mod automation;
pub mod control;
pub mod curves;
pub mod formula;
pub mod levels;
pub mod mixer;
pub mod mode;
pub mod readout;
mod registry;
pub mod rest;
pub mod stage;
pub mod typed;

pub use automation::{Automation, Eyes, Finding, Opening};
pub use control::{Bend, Choice, Control, Drawing, Drawn, Entry, Notches, Slider, Switch};
pub use formula::Formula;
pub use mode::{Disc, Found, Gesture, Hand, Laying, Mode, Picked, Veil};
pub use readout::{Axis, Readout, Unit, number};
pub use registry::{CURVES, LEVELS, MIXER, SATURATION};
pub use rest::Rest;
pub use stage::Stage;

use oni_core::auto::Modes;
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
            Tab::Colour => "Colour",
            Tab::Details => "Details",
            Tab::Dedust => oni_i18n::marked("De-dust"),
        }
    }

    /// A canvas tool's pane, opened from its key in the bar and left by Done or Cancel, its mode held while it shows.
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
}

impl Param {
    /// The label the panel shows on `s`, its ends in the order the hand reaches them.
    pub fn label_on(&self, s: &PipelineSettings) -> &'static str {
        self.turned.filter(|_| s.mode.inverts_gain_sense()).unwrap_or(self.label)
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

    pub fn choice(&self) -> Option<&Choice> {
        match &self.control {
            Control::Choice(c) => Some(c),
            _ => None,
        }
    }

    /// The stages its automations read, in the render's order.
    pub fn looks_at(&self) -> Vec<Stage> {
        let mut stages: Vec<Stage> = self.automations.iter().map(|a| a.looks_at()).collect();
        stages.sort();
        stages.dedup();
        stages
    }

    /// A slider's value on the photo.
    pub fn value(&self, s: &PipelineSettings) -> Option<f32> {
        self.slider().map(|k| k.knob.get(s))
    }

    /// A slider's rest on the photo under the automatic modes `modes`.
    pub fn rest(&self, s: &PipelineSettings, modes: Modes) -> Option<f32> {
        self.slider().map(|k| k.rest.of(k.knob, s, modes))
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
pub const FOLDED: [&str; 11] = [
    oni_i18n::marked("More Colour Settings"),
    "Flat-Field",
    "Lens Corrections",
    oni_i18n::marked("Filtration"),
    "Highlight Detail",
    oni_i18n::marked("Camera Matrix"),
    oni_i18n::marked("Scan Profile"),
    registry::LEVELS,
    registry::CURVES,
    registry::MIXER,
    registry::SATURATION,
];

/// The blocks of `tab`, in the panel's order: a mode's first, as the photo may wait on it, the drawn editors last.
pub fn blocks(tab: Tab) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for m in mode::all().iter().filter(|m| m.tab() == tab) {
        if !out.contains(&m.block()) {
            out.push(m.block());
        }
    }
    let (drawn, laid): (Vec<&Param>, Vec<&Param>) = all().iter().filter(|p| p.tab == tab).partition(|p| p.drawn().is_some());
    let sections = mode::all().iter().filter(|m| m.tab() == tab).flat_map(|m| m.sections().iter().copied());
    for block in laid.iter().map(|p| p.block).chain(sections).chain(drawn.iter().map(|p| p.block)) {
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
