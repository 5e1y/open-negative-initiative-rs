//! The registry: every parameter declared once, tab by tab, in the panel's order.

use crate::automation::{Automation, Balance, WhitePoint};
use crate::control::{Bend, Choice, Control, Drawing, Drawn, Entry, Notches, Slider, Switch};
use crate::readout::{Axis, Readout};
use crate::{Formula, Param, Prefs, Rest, Stage, Tab};
use oni_core::knob::Knob;
use oni_settings::PipelineSettings;

mod colour;
mod details;
mod roll;

pub use colour::{CURVES, SATURATION};
pub(crate) use colour::MIXER;
pub use roll::LEVELS;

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

/// A slider, shown on every photo.
fn slider(id: &'static str, label: &'static str, at: (Tab, &'static str), stage: Stage, formula: Formula, control: Slider) -> Param {
    Param { id, label, turned: None, tab: at.0, block: at.1, formula, control: Control::Slider(control), stage, automations: Vec::new(), shown: always, clears: None }
}

/// A choice laid as a menu.
fn choice(id: &'static str, label: &'static str, at: (Tab, &'static str), stage: Stage, formula: Formula, choice: Choice) -> Param {
    Param { id, label, turned: None, tab: at.0, block: at.1, formula, control: Control::Choice(choice), stage, automations: Vec::new(), shown: always, clears: None }
}

/// A switch, shown on every photo.
fn switch(id: &'static str, label: &'static str, at: (Tab, &'static str), stage: Stage, formula: Formula, switch: Switch) -> Param {
    Param { id, label, turned: None, tab: at.0, block: at.1, formula, control: Control::Switch(switch), stage, automations: Vec::new(), shown: always, clears: None }
}

/// A plot of several values, its rest laid by `rest`.
fn drawn(id: &'static str, at: (Tab, &'static str), stage: Stage, formula: Formula, drawn: Drawn, rest: fn(&mut PipelineSettings)) -> Param {
    let control = Control::Drawn(drawn);
    Param { id, label: at.1, turned: None, tab: at.0, block: at.1, formula, control, stage, automations: Vec::new(), shown: always, clears: Some(rest) }
}

/// Keys, one each of `automations`.
fn keys(id: &'static str, label: &'static str, at: (Tab, &'static str), stage: Stage, formula: Formula, automations: Vec<Box<dyn Automation>>) -> Param {
    Param { id, label, turned: None, tab: at.0, block: at.1, formula, control: Control::Keys, stage, automations, shown: always, clears: None }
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
