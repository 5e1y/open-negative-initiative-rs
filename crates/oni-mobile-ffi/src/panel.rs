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

#[derive(uniffi::Enum)]
pub enum Control {
    /// A value on its track: where it stands and where it rests, from 0 to 1, its notches there, its readout.
    Slider {
        id: String,
        label: String,
        position: f32,
        rest: f32,
        notches: Vec<f32>,
        readout: String,
        idle: bool,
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
    },
    Switch {
        id: String,
        label: String,
        on: bool,
        idle: bool,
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
                readout: k.readout(stored, None),
                idle,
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
            Control::Choice { id, label, options, chosen: (c.chosen)(s).map(str::to_string), idle }
        }
        oni_params::Control::Switch(w) => Control::Switch { id, label, on: (w.on)(s), idle },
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

    pub fn undo(&self) {
        self.command(Command::Undo);
    }

    pub fn redo(&self) {
        self.command(Command::Redo);
    }

    /// The bar's reset: the photo back on its imported state, its framing kept.
    pub fn reset(&self) {
        self.command(Command::Reset);
    }
}

impl Core {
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
