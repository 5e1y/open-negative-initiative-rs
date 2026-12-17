//! The phone's panel: the parameters of the Roll and Colour tabs a finger reaches, laid from `oni_params` as the
//! desktop's panel is, each edit a command of the one store.

use crate::roll::Reader;
use crate::{Core, Done, failed};
use oni_core::command::{Command, Each};
use oni_i18n::tr;
use oni_params::{Automation, Param, Prefs, Tab};
use oni_settings::PipelineSettings;
use std::sync::Arc;

/// Blocks the phone leaves to the desktop: those drawn on a plot, the curves, hues and saturation, and the photo's
/// own flat-field, which the roll's Prepare lays.
const LEFT: [&str; 4] = ["More Colour Settings", "Curves", "Flat-Field", "Levels"];

#[derive(uniffi::Record)]
pub struct Entry {
    pub key: Option<String>,
    pub name: String,
    pub group: String,
}

/// An automatic key: its automation's id, its name and whether the photo stands on what it laid.
#[derive(uniffi::Record)]
pub struct Key {
    pub id: String,
    pub label: String,
    pub pressed: bool,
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
}

impl From<oni_params::Figure> for Readout {
    fn from(f: oni_params::Figure) -> Readout {
        Readout { lean: f.lean.map(str::to_string), value: f.value, unit: f.unit.to_string(), spaced: f.spaced }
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
        idle: bool,
        idle_reason: Option<Idle>,
        keys: Vec<Key>,
        lit: Lit,
        knob: Option<Ink>,
    },
    Choice {
        id: String,
        label: String,
        options: Vec<Entry>,
        chosen: Option<String>,
        idle: bool,
        idle_reason: Option<Idle>,
    },
    Switch {
        id: String,
        label: String,
        on: bool,
        idle: bool,
        idle_reason: Option<Idle>,
    },
    Keys {
        id: String,
        label: String,
        keys: Vec<Key>,
    },
}

#[derive(uniffi::Record)]
pub struct Block {
    pub tab: String,
    pub name: String,
    pub controls: Vec<Control>,
}

fn prefs() -> Prefs {
    Prefs { base_radius: oni_measure::pipette::radius(oni_measure::roll::BASE_RADIUS), ..Prefs::default() }
}

/// Whether the phone lays `p` on `s`.
fn reached(p: &Param, s: &PipelineSettings) -> bool {
    matches!(p.tab, Tab::Roll | Tab::Colour) && !LEFT.contains(&p.block) && !matches!(p.control, oni_params::Control::Drawn(_)) && (p.shown)(s, prefs())
}

fn keys(p: &Param, s: &PipelineSettings) -> Vec<Key> {
    p.automations.iter().filter(|a| a.serves(s)).map(|a| Key { id: a.id().to_string(), label: tr(a.label()).to_string(), pressed: a.shown(s) }).collect()
}

fn control(p: &Param, s: &PipelineSettings) -> Option<Control> {
    let (id, label, idle) = (p.id.to_string(), tr(p.label_on(s)).to_string(), (p.idle)(s));
    let idle_reason = idle.then(|| (p.why)(s)).flatten().map(|w| Idle { said: tr(w.said).to_string(), prepare: w.unlocks.map(PrepareStep::from) });
    Some(match &p.control {
        oni_params::Control::Slider(k) => {
            let stored = k.knob.get(s);
            let rest = k.rest.of(k.knob, s, oni_core::auto::Modes::current());
            let notches = k.levels(s).unwrap_or_default().iter().map(|l| k.position(s, *l)).collect();
            Control::Slider {
                id,
                label,
                position: k.position(s, stored),
                rest: k.position(s, rest),
                notches,
                readout: k.figure(stored, None, oni_i18n::current()).into(),
                idle,
                idle_reason,
                keys: keys(p, s),
                lit: k.lit().into(),
                knob: k.knob_hue.map(Ink::from),
            }
        }
        oni_params::Control::Choice(c) => {
            let options = (c.options)(s, prefs())
                .into_iter()
                .map(|e| Entry { key: e.key.map(str::to_string), name: tr(e.name).to_string(), group: tr(e.group).to_string() })
                .collect();
            Control::Choice { id, label, options, chosen: (c.chosen)(s).map(str::to_string), idle, idle_reason }
        }
        oni_params::Control::Switch(w) => Control::Switch { id, label, on: (w.on)(s), idle, idle_reason },
        oni_params::Control::Keys => Control::Keys { id, label, keys: keys(p, s) },
        oni_params::Control::Drawn(_) => return None,
    })
}

fn param(id: &str) -> Done<&'static Param> {
    oni_params::get(id).ok_or_else(|| failed(format!("No parameter {id}.")))
}

#[uniffi::export]
impl Core {
    /// The panel on the open photo, block by block in the desktop's order.
    pub fn panel(&self) -> Done<Vec<Block>> {
        let st = self.lock();
        st.path()?;
        let s = st.settings();
        let mut blocks: Vec<Block> = Vec::new();
        for p in oni_params::all().iter().filter(|p| reached(p, s)) {
            let Some(c) = control(p, s) else { continue };
            let (tab, name) = (tr(p.tab.label_on(s)).to_string(), tr(p.block).to_string());
            match blocks.last_mut() {
                Some(b) if b.name == name && b.tab == tab => b.controls.push(c),
                _ => blocks.push(Block { tab, name, controls: vec![c] }),
            }
        }
        Ok(blocks)
    }

    /// A finger lands on a control: what it moves, choices and switches included, is one step, recorded as it lifts.
    pub fn begin_gesture(&self) {
        self.lock().store.hold();
    }

    pub fn end_gesture(&self) {
        let mut st = self.lock();
        st.store.release();
        st.store.flush();
    }

    /// Slider `id` at `position` on its track, from 0 to 1, and the slider as it now reads: a finger's move redraws its
    /// own control alone, the whole panel read again once the hand lifts.
    pub fn set_slider(&self, id: String, position: f32) -> Done<Control> {
        let p = param(&id)?;
        let oni_params::Control::Slider(k) = &p.control else {
            return Err(failed("Not a slider."));
        };
        let mut st = self.lock();
        let value = k.at(st.settings(), position);
        st.store.apply(Command::Set { knob: k.knob, value });
        let read = control(p, st.settings()).ok_or_else(|| failed("The slider is out of reach."));
        drop(st);
        self.draw();
        read
    }

    /// Slider `id` back on its rest, as a double tap lays it.
    pub fn rest_slider(&self, id: String) -> Done<()> {
        let p = param(&id)?;
        let oni_params::Control::Slider(k) = &p.control else {
            return Err(failed("Not a slider."));
        };
        let mut st = self.lock();
        let value = k.rest.of(k.knob, st.settings(), oni_core::auto::Modes::current());
        st.store.apply(Command::Set { knob: k.knob, value });
        st.store.release();
        st.store.flush();
        drop(st);
        self.draw();
        Ok(())
    }

    pub fn choose(&self, id: String, key: Option<String>) -> Done<()> {
        let p = param(&id)?;
        let oni_params::Control::Choice(c) = &p.control else {
            return Err(failed("Not a choice."));
        };
        self.command(c.taken(key.as_deref()));
        Ok(())
    }

    pub fn switch(&self, id: String, on: bool) -> Done<()> {
        let p = param(&id)?;
        let oni_params::Control::Switch(w) = &p.control else {
            return Err(failed("Not a switch."));
        };
        self.command(w.turned(on));
        Ok(())
    }

    /// Automatic key `id` pressed: it reads the open photo and lays what it read, one step.
    pub fn press(&self, id: String) -> Done<()> {
        let a: &'static dyn Automation = oni_params::automations().find(|a| a.id() == id).ok_or_else(|| failed(format!("No key {id}.")))?;
        let (path, s) = {
            let st = self.lock();
            (st.path()?, st.settings().clone())
        };
        let found = a.read(&Reader, &path, &s).ok_or_else(|| failed(tr("Auto found nothing to read on this photo.")))?;
        let found = Arc::new(found);
        self.command(Command::Each(Each::new(move |p, s| if p == path { a.lay(&found, s) } else { s.clone() })));
        Ok(())
    }

    /// The last step taken back; what it moved, none where nothing was left to undo.
    pub fn undo(&self) -> Vec<Change> {
        self.taken_back(Command::Undo)
    }

    /// The last step undone laid again; what it moved, none where nothing was left to redo.
    pub fn redo(&self) -> Vec<Change> {
        self.taken_back(Command::Redo)
    }

    /// The bar's reset: the photo back on its imported state, its framing kept.
    pub fn reset(&self) {
        self.command(Command::Reset);
    }
}

impl Core {
    /// An undo or a redo, and what it moved on the open photo, read from its settings on either side of it.
    fn taken_back(&self, c: Command) -> Vec<Change> {
        let undoing = matches!(c, Command::Undo);
        let (mark, before) = {
            let mut st = self.lock();
            // A step still held is recorded first, as the undo itself does, so the mark read is the one it walks from.
            st.store.release();
            (st.store.history().undo_mark(), st.path().ok().map(|_| st.settings().clone()))
        };
        self.command(c);
        let st = self.lock();
        let history = st.store.history();
        if history.undo_mark() == mark {
            return Vec::new();
        }
        let step = if undoing { history.next_redo() } else { history.next_undo() };
        let named = step.map(|s| s.label.clone()).filter(|l| !l.is_empty());
        let after = st.path().ok().map(|_| st.settings());
        changes(before.as_ref(), after, named)
    }

    fn command(&self, c: Command) {
        let refused = {
            let mut st = self.lock();
            st.store.apply(c);
            // A command under a held hand joins its step, recorded and written as the hand lifts.
            let flushed = if st.store.holding() {
                None
            } else {
                st.store.release();
                st.store.flush()
            };
            st.store.failure.take().or(flushed)
        };
        self.draw();
        if let Some(why) = refused {
            self.screens.refuse(why);
        }
    }
}

/// Every control of the panel on either settings whose value differs between them, in the panel's order; else one
/// change named `named`, the turn or the mirror the step moved, or the edits.
fn changes(before: Option<&PipelineSettings>, after: Option<&PipelineSettings>, named: Option<String>) -> Vec<Change> {
    let moved = |p: &Param, b: &PipelineSettings, a: &PipelineSettings| match &p.control {
        oni_params::Control::Slider(k) => k.knob.get(b) != k.knob.get(a),
        oni_params::Control::Choice(c) => (c.chosen)(b) != (c.chosen)(a),
        oni_params::Control::Switch(w) => (w.on)(b) != (w.on)(a),
        oni_params::Control::Keys => keys(p, b).iter().map(|k| k.pressed).ne(keys(p, a).iter().map(|k| k.pressed)),
        oni_params::Control::Drawn(_) => false,
    };
    let (Some(b), Some(a)) = (before, after) else {
        return vec![Change { id: None, label: named.unwrap_or_else(|| tr("Edits").to_string()) }];
    };
    let controls: Vec<Change> = oni_params::all()
        .iter()
        .filter(|p| (reached(p, b) || reached(p, a)) && moved(p, b, a))
        .map(|p| Change { id: Some(p.id.to_string()), label: tr(p.label_on(a)).to_string() })
        .collect();
    if !controls.is_empty() {
        return controls;
    }
    let (gb, ga) = (&b.geometry, &a.geometry);
    let label = match named {
        Some(label) => label,
        None if gb.quarter_turns != ga.quarter_turns => tr("Rotate").to_string(),
        None if gb.mirrored != ga.mirrored => tr("Mirror Horizontally").to_string(),
        None => tr("Edits").to_string(),
    };
    vec![Change { id: None, label }]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(id: &str, s: &PipelineSettings, v: f32) -> PipelineSettings {
        let k = oni_params::get(id).and_then(Param::slider).expect("a slider");
        k.knob.set(s, v)
    }

    #[test]
    fn an_undo_names_each_control_it_moved_in_the_panels_order() {
        let s = PipelineSettings::default();
        let warmer = moved("colour.temperature", &moved("lighting.exposure", &s, 0.35), 0.2);
        let ids = |c: Vec<Change>| c.into_iter().map(|c| c.id).collect::<Vec<_>>();
        let taken = ids(changes(Some(&warmer), Some(&s), None));
        let (temperature, exposure) = (Some("colour.temperature".to_string()), Some("lighting.exposure".to_string()));
        assert!(taken.contains(&temperature) && taken.contains(&exposure), "{taken:?}");
        let order = |id| oni_params::all().iter().position(|p| Some(p.id.to_string()) == id);
        assert!(order(taken[0].clone()) < order(taken[1].clone()), "the panel's order");
        // Twin: the same settings on both sides moved nothing a control shows.
        assert_eq!(changes(Some(&s), Some(&s), None), vec![Change { id: None, label: tr("Edits").to_string() }]);
    }

    #[test]
    fn an_idle_control_says_why_and_the_step_that_brings_it_in() {
        let reason = |s: &PipelineSettings| match control(param("flat.amount").unwrap(), s) {
            Some(Control::Slider { idle, idle_reason, .. }) => (idle, idle_reason),
            _ => panic!("a slider"),
        };
        let unmasked = PipelineSettings::default();
        let (idle, why) = reason(&unmasked);
        assert!(idle);
        assert_eq!(why.map(|w| (w.said, w.prepare)), Some((tr("Available with a flat-field").to_string(), Some(PrepareStep::FlatField))));
        // Twin: a masked photo's flat-field acts, and says nothing.
        let mut masked = unmasked.clone();
        masked.flat_field.mask = oni_settings::frame::FlatFieldMask::ValoiEasy35V1;
        assert_eq!(reason(&masked), (false, None));
    }

    #[test]
    fn an_undo_that_moved_no_control_says_its_step() {
        let s = PipelineSettings::default();
        let mut turned = s.clone();
        turned.geometry.quarter_turns = 1;
        assert_eq!(changes(Some(&turned), Some(&s), None), vec![Change { id: None, label: tr("Rotate").to_string() }]);
        let mut mirrored = s.clone();
        mirrored.geometry.mirrored = true;
        assert_eq!(changes(Some(&s), Some(&mirrored), None)[0].label, tr("Mirror Horizontally"));
        let named = changes(Some(&turned), Some(&s), Some("Prepare".to_string()));
        assert_eq!(named[0].label, "Prepare", "a step's own name first");
        // Twin: a turn read as a mirror would name the other key.
        assert_ne!(changes(Some(&turned), Some(&s), None)[0].label, tr("Mirror Horizontally"));
    }
}
