//! The registry: every parameter declared once, tab by tab, in the panel's order.

use crate::automation::{Automation, Balance, WhitePoint};
use crate::control::{Bend, Choice, Control, Drawing, Drawn, Entry, Fill, Hue, Notches, Slider, Switch};
use crate::readout::{Axis, Quantity, Readout};
use crate::{Formula, Param, Prefs, Rest, Stage, Tab, Unlock, Why};
use oni_core::knob::{Channel, Knob};
use oni_settings::PipelineSettings;

mod colour;
mod details;
mod roll;

pub use colour::{CURVES, SATURATION};
pub(crate) use colour::MIXER;
pub use roll::{FILTRATION, LEVELS, STRETCH};

pub(super) fn all() -> Vec<Param> {
    let mut out = roll::all();
    out.extend(details::crop());
    out.extend(colour::all());
    out.extend(details::all());
    out
}

fn always(_: &PipelineSettings, _: Prefs) -> bool {
    true
}

fn digital(s: &PipelineSettings, _: Prefs) -> bool {
    s.mode.is_digital()
}

fn slide(s: &PipelineSettings, _: Prefs) -> bool {
    s.mode.is_slide()
}

fn not_slide(s: &PipelineSettings, _: Prefs) -> bool {
    !s.mode.is_slide()
}

/// A photo with colour to move: a black and white one holds one grey, which no colour tool reaches.
fn coloured(s: &PipelineSettings, _: Prefs) -> bool {
    !s.is_monochrome()
}

/// A parameter laid by `control`, shown on every photo, nothing more to it.
fn param(id: &'static str, label: &'static str, at: (Tab, &'static str), stage: Stage, formula: Formula, control: Control) -> Param {
    let (tab, block) = at;
    Param { id, label, turned: None, tab, block, formula, control, stage, automations: Vec::new(), shown: always, clears: None, told: None, idle: never, why: unexplained }
}

/// A channel's track from its complement to its own hue, as a move along it turns the print.
fn bipolar(c: Channel) -> Fill {
    match c {
        Channel::Red => Fill::Bipolar(Hue::Cyan, Hue::Red),
        Channel::Green => Fill::Bipolar(Hue::Magenta, Hue::Green),
        Channel::Blue => Fill::Bipolar(Hue::Yellow, Hue::Blue),
    }
}

fn never(_: &PipelineSettings) -> bool {
    false
}

fn unexplained(_: &PipelineSettings) -> Option<Why> {
    None
}

/// A slider, shown on every photo.
fn slider(id: &'static str, label: &'static str, at: (Tab, &'static str), stage: Stage, formula: Formula, control: Slider) -> Param {
    param(id, label, at, stage, formula, Control::Slider(control))
}

/// A choice laid as a menu.
fn choice(id: &'static str, label: &'static str, at: (Tab, &'static str), stage: Stage, formula: Formula, choice: Choice) -> Param {
    param(id, label, at, stage, formula, Control::Choice(choice))
}

/// A switch, shown on every photo.
fn switch(id: &'static str, label: &'static str, at: (Tab, &'static str), stage: Stage, formula: Formula, switch: Switch) -> Param {
    param(id, label, at, stage, formula, Control::Switch(switch))
}

/// A plot of several values, its rest laid by `rest`.
fn drawn(id: &'static str, at: (Tab, &'static str), stage: Stage, formula: Formula, drawn: Drawn, rest: fn(&mut PipelineSettings)) -> Param {
    Param { clears: Some(rest), ..param(id, at.1, at, stage, formula, Control::Drawn(drawn)) }
}

/// Keys, one each of `automations`.
fn keys(id: &'static str, label: &'static str, at: (Tab, &'static str), stage: Stage, formula: Formula, automations: Vec<Box<dyn Automation>>) -> Param {
    Param { automations, ..param(id, label, at, stage, formula, Control::Keys) }
}

/// The builder's touches on a declared parameter.
trait Touch {
    fn axis(self, axis: Axis) -> Self;
    fn inverted(self) -> Self;
    fn bend(self, bend: Bend) -> Self;
    fn rest(self, rest: Rest) -> Self;
    fn notched(self, levels: fn(&PipelineSettings) -> Option<Vec<f32>>, names: fn(&PipelineSettings, usize) -> Option<&'static str>) -> Self;
    fn on_scan(self, f: fn(f32, f64) -> f32) -> Self;
    fn shown(self, shown: fn(&PipelineSettings, Prefs) -> bool) -> Self;
    fn turned(self, label: &'static str) -> Self;
    fn automation(self, a: Box<dyn Automation>) -> Self;
    fn clears(self, f: fn(&mut PipelineSettings)) -> Self;
    fn told(self, f: fn(&PipelineSettings) -> Option<String>) -> Self;
    /// Idle where `f` holds, for the reason `why` gives: an idle predicate never comes without its reason.
    fn idle_because(self, f: fn(&PipelineSettings) -> bool, why: fn(&PipelineSettings) -> Option<Why>) -> Self;
}

impl Touch for Param {
    fn axis(self, axis: Axis) -> Self {
        self.with(|s| s.axis = Some(axis))
    }

    fn inverted(self) -> Self {
        self.with(|s| s.inverted = true)
    }

    fn bend(self, bend: Bend) -> Self {
        self.with(|s| s.bend = bend)
    }

    fn rest(self, rest: Rest) -> Self {
        self.with(|s| s.rest = rest)
    }

    fn notched(self, levels: fn(&PipelineSettings) -> Option<Vec<f32>>, names: fn(&PipelineSettings, usize) -> Option<&'static str>) -> Self {
        self.with(|s| s.notches = Notches::On { levels, names })
    }

    fn on_scan(self, f: fn(f32, f64) -> f32) -> Self {
        self.with(|s| s.on_scan = Some(f))
    }

    fn shown(mut self, shown: fn(&PipelineSettings, Prefs) -> bool) -> Self {
        self.shown = shown;
        self
    }

    fn turned(mut self, label: &'static str) -> Self {
        self.turned = Some(label);
        self
    }

    fn automation(mut self, a: Box<dyn Automation>) -> Self {
        self.automations.push(a);
        self
    }

    fn clears(mut self, f: fn(&mut PipelineSettings)) -> Self {
        self.clears = Some(f);
        self
    }

    fn told(mut self, f: fn(&PipelineSettings) -> Option<String>) -> Self {
        self.told = Some(f);
        self
    }

    fn idle_because(mut self, f: fn(&PipelineSettings) -> bool, why: fn(&PipelineSettings) -> Option<Why>) -> Self {
        (self.idle, self.why) = (f, why);
        self
    }
}

trait WithSlider {
    fn with(self, f: impl FnOnce(&mut Slider)) -> Self;
}

impl WithSlider for Param {
    fn with(mut self, f: impl FnOnce(&mut Slider)) -> Self {
        if let Control::Slider(s) = &mut self.control {
            f(s);
        }
        self
    }
}

/// The automatic balance's five choices, in the segments' order.
fn balances() -> Vec<Box<dyn Automation>> {
    oni_core::balance::Auto::ALL.into_iter().map(|a| Box::new(Balance(a)) as Box<dyn Automation>).collect()
}

fn white_point() -> Box<dyn Automation> {
    Box::new(WhitePoint)
}
