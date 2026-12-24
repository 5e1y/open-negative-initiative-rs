//! The phone's panel: the parameters of the Roll and Colour tabs a finger reaches, laid from `oni_params` as the
//! desktop's panel is, each edit a command of the one store.

use crate::roll::Reader;
use crate::{Core, Done, State, failed};
use oni_core::command::{Command, Each};
use oni_i18n::{Language, tr};
use oni_params::{Automation, Param, Prefs, Tab};
use oni_settings::PipelineSettings;
use std::sync::Arc;

mod field;
mod kinds;
#[cfg(test)]
mod tests;

pub(crate) use field::FIELD;
pub use kinds::*;
pub(crate) use kinds::LEFT;

/// Whether `p` belongs to the roll rather than its photo: the Roll tab's settings and the film's stock. Each channel's
/// gain and stretch are the photo's own, among its effects, so a cast the roll's alignment leaves can be moved on one photo.
fn roll_wide(p: &Param) -> bool {
    (p.tab == Tab::Roll && ![oni_params::FILTRATION, oni_params::STRETCH].contains(&p.block)) || p.id == "film.stock"
}

/// An engine text in `language`, in the phone's own words where its catalogue keys them under `phone`, else the
/// desktop's: the phone names the flat-field the light source photo.
fn worded(language: Language, english: &'static str) -> &'static str {
    // Named `trc` so `scripts/i18n` keys each text under its context.
    let trc = |context, text| oni_i18n::contextual(language, context, text);
    let phone = match english {
        "Flat-Field" => trc("phone", "Flat-Field"),
        "Available with a flat-field" => trc("phone", "Available with a flat-field"),
        _ => None,
    };
    phone.or_else(|| oni_i18n::translated(language, english, None)).unwrap_or(english)
}

/// A name in capitals as its language writes them, accents kept: the screen never changes a word's case.
fn caps(name: &str) -> String {
    name.to_uppercase()
}

fn prefs() -> Prefs {
    Prefs { base_radius: oni_measure::pipette::radius(oni_measure::roll::BASE_RADIUS), laboratory: true, ..Prefs::default() }
}

/// Whether the phone lays `p` on `s`: the Roll and Colour tabs, and the Crop tab's sliders (its angle) beside its turn.
fn reached(p: &Param, s: &PipelineSettings) -> bool {
    let tab = matches!(p.tab, Tab::Roll | Tab::Colour) || p.tab == Tab::Crop && matches!(p.control, oni_params::Control::Slider(_));
    tab && !LEFT.contains(&p.block) && !matches!(p.control, oni_params::Control::Drawn(_)) && (p.shown)(s, prefs())
}

/// `g` straightened to `angle` on an image of `image` pixels, its crop shrunk so no corner falls outside the photo. A
/// frame the phone fitted for its own angle grows back from the whole photo, so neither a turn back nor a rest ratchets.
fn straight(g: &oni_settings::frame::Geometry, angle: f32, image: (f64, f64)) -> oni_settings::frame::Geometry {
    let whole = oni_settings::frame::Geometry { crop: oni_settings::cg::Rect::UNIT, ..*g };
    let fitted = whole.straightened(g.angle, image).crop;
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    let own = near(g.crop.x, fitted.x) && near(g.crop.y, fitted.y) && near(g.crop.width, fitted.width) && near(g.crop.height, fitted.height);
    if own { whole.straightened(angle, image) } else { g.straightened(angle, image) }
}

/// The command laying slider `k` at `value` on the open photo: the angle straightens its frame with it.
fn setting(st: &mut crate::State, k: &oni_params::control::Slider, value: f32) -> Done<Command> {
    if k.knob != oni_core::knob::Knob::Angle {
        return Ok(Command::Set { knob: k.knob, value });
    }
    let image = st.negative()?.full();
    let mut s = st.settings().clone();
    let (lo, hi) = oni_settings::frame::Geometry::ANGLE_RANGE;
    s.geometry = straight(&s.geometry, value.clamp(lo, hi), image);
    Ok(Command::Write(Box::new(s)))
}

/// Each key of `p` serving `s`, its latch read on `s` and on `fresh`, the frame as the roll lays it before any edit.
fn keys_on(p: &Param, s: &PipelineSettings, fresh: &PipelineSettings) -> Vec<Key> {
    p.automations
        .iter()
        .filter(|a| a.serves(s))
        .map(|a| Key { id: a.id().to_string(), label: tr(a.label()).to_string(), pressed: a.shown(s), departed: a.shown(s) != a.shown(fresh) })
        .collect()
}

fn keys(p: &Param, s: &PipelineSettings) -> Vec<Key> {
    keys_on(p, s, &oni_core::compare::reference(s))
}

/// `p`'s control on `s`. A control is departed where the hand left it off its rest: a slider off both its double tap's
/// and the fresh frame's (the roll's frame before any edit, what the modes laid), a choice or key off the latter.
fn control(p: &Param, s: &PipelineSettings) -> Option<Control> {
    let (id, label, idle) = (p.id.to_string(), worded(oni_i18n::current(), p.label_on(s)).to_string(), (p.idle)(s));
    let fresh = oni_core::compare::reference(s);
    let idle_reason = idle.then(|| (p.why)(s)).flatten().map(|w| Idle { said: worded(oni_i18n::current(), w.said).to_string(), prepare: w.unlocks.map(PrepareStep::from) });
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
                readout: Readout::of(k, s, stored, rest, oni_i18n::current()),
                fine: Readout::fine(k, s, stored, rest, oni_i18n::current()),
                idle,
                idle_reason,
                keys: keys_on(p, s, &fresh),
                lit: k.lit().into(),
                knob: k.knob_hue.map(Ink::from),
                at_rest: stored == rest || stored == k.knob.get(&fresh),
                departed: stored != rest && stored != k.knob.get(&fresh),
            }
        }
        oni_params::Control::Choice(c) => {
            let options = (c.options)(s, prefs())
                .into_iter()
                .map(|e| Entry { key: e.key.map(str::to_string), name: tr(e.name).to_string(), group: tr(e.group).to_string() })
                .collect();
            let departed = (c.chosen)(s) != (c.chosen)(&fresh);
            // Taken afresh from another option, the one chosen lays what it lays; a value moved since stands apart.
            let chosen = (c.chosen)(s);
            let other = if chosen.is_some() { None } else { (c.options)(s, prefs()).into_iter().find_map(|e| e.key) };
            let retouched = (c.choose)(&(c.choose)(s, other), chosen) != *s;
            Control::Choice { id, label, options, chosen: (c.chosen)(s).map(str::to_string), idle, idle_reason, at_rest: !departed, departed, retouched }
        }
        oni_params::Control::Keys => {
            let keys = keys_on(p, s, &fresh);
            let departed = keys.iter().any(|k| k.departed);
            Control::Keys { id, label, keys, at_rest: !departed, departed }
        }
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
            // The square stands where the first of what it holds would.
            let c = if field::holds(p.id) { (p.id == field::FIRST).then(|| field::control(s)).flatten() } else { control(p, s) };
            let Some(c) = c else { continue };
            let (tab, name, roll) = (tr(p.tab.label_on(s)).to_string(), worded(oni_i18n::current(), p.block).to_string(), roll_wide(p));
            let (frame, laboratory) = (p.tab == Tab::Crop, p.stage == oni_params::Stage::Rescue);
            match blocks.last_mut() {
                Some(b) if b.name == name && b.tab == tab && b.roll == roll => b.controls.push(c),
                _ => blocks.push(Block { tab, caps: caps(&name), name, controls: vec![c], roll, frame, laboratory }),
            }
        }
        Ok(blocks)
    }

    /// A finger lands on a control: what it moves, choices included, is one step, recorded as it lifts.
    pub fn begin_gesture(&self) {
        self.lock().store.hold();
    }

    /// The hand lifted: its step recorded, written by the host's next flush, and a control's light frames laid sharp.
    pub fn end_gesture(&self) {
        let held = {
            let mut st = self.lock();
            let held = st.store.holding();
            st.store.release();
            held
        };
        if held {
            self.draw();
        }
    }

    /// Slider `id` at `position` on its track, from 0 to 1, and the slider as it now reads: a finger's move redraws its
    /// own control alone, the whole panel read again once the hand lifts.
    pub fn set_slider(&self, id: String, position: f32) -> Done<Control> {
        let p = param(&id)?;
        let oni_params::Control::Slider(k) = &p.control else {
            return Err(failed(tr("Not a slider.")));
        };
        let mut st = self.lock();
        let value = k.at(st.settings(), position);
        let command = setting(&mut st, k, value)?;
        st.store.apply(command);
        let read = control(p, st.settings()).ok_or_else(|| failed(tr("The slider is out of reach.")));
        let refused = st.store.failure.take();
        drop(st);
        self.draw();
        if let Some(why) = refused {
            self.screens.refuse(why);
        }
        read
    }

    /// Slider `id` back on its rest, as a double tap lays it.
    pub fn rest_slider(&self, id: String) -> Done<()> {
        let p = param(&id)?;
        let oni_params::Control::Slider(_) = &p.control else {
            return Err(failed(tr("Not a slider.")));
        };
        self.rest_control(id)
    }

    /// Control `id` back on its rest, as a double tap lays it, one step: a slider on its rest, a choice on the option the
    /// fresh frame holds; a hand's gesture held is let go with it.
    pub fn rest_control(&self, id: String) -> Done<()> {
        let mut st = self.lock();
        let s = st.settings().clone();
        let command = if id == FIELD {
            Command::Write(Box::new(field::rested(&s)?))
        } else {
            match &param(&id)?.control {
                oni_params::Control::Slider(k) => setting(&mut st, k, k.rest.of(k.knob, &s, oni_core::auto::Modes::current()))?,
                oni_params::Control::Choice(c) => c.taken((c.chosen)(&oni_core::compare::reference(&s))),
                _ => return Err(failed(tr("This control has no rest."))),
            }
        };
        // Recorded as it lands, with a hand's gesture still held.
        st.store.hold();
        st.store.apply(command);
        st.store.release();
        drop(st);
        self.draw();
        Ok(())
    }

    pub fn choose(&self, id: String, key: Option<String>) -> Done<()> {
        let p = param(&id)?;
        let oni_params::Control::Choice(c) = &p.control else {
            return Err(failed(tr("Not a choice.")));
        };
        self.command(c.taken(key.as_deref()));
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

    /// Whether the bar's reset would change nothing on the open photo; false with no photo open.
    pub fn rested(&self) -> bool {
        let st = self.lock();
        st.path().is_ok() && rests(st.settings())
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
        let refused = {
            let mut st = self.lock();
            // A photo laid back as it stood before it read itself is drawn once it has read itself again.
            self.written_last(&mut st, |st| st.store.apply(c), |st| {
                if !waits(st) {
                    self.draw_as(st, |s| s.clone());
                }
            });
            settled(&mut st)
        };
        self.read_back();
        self.lay_known(&mut self.lock());
        if let Some(why) = refused {
            self.screens.refuse(why);
        }
        self.read_behind();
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

    /// The open photo read as its opening reads it, where a step laid it back as it stood before.
    fn read_back(&self) {
        let st = self.lock();
        let (Ok(path), Some(index)) = (st.path(), st.open) else { return };
        if !waits(&st) {
            return;
        }
        let before = st.settings().clone();
        let Ok(st) = self.read_open(st, &path, &self.screens.asking.of(index as u32)) else { return };
        let after = st.settings().clone();
        self.followed(&st, &[(path, before)], |_| Some(after.clone()));
        self.draw_as(&st, |s| s.clone());
    }

    fn command(&self, c: Command) {
        let refused = {
            let mut st = self.lock();
            self.seen_first(&mut st, |st| st.store.apply(c), || ());
            settled(&mut st)
        };
        if let Some(why) = refused {
            self.screens.refuse(why);
        }
    }
}

/// Whether the open photo stands as it stood before it read itself: its window or its own reading still to come.
fn waits(st: &State) -> bool {
    let s = st.settings();
    st.path().is_ok() && crate::roll::reference(s).is_some_and(|r| r.unread() || s.geometry.measure_window.is_none())
}

/// Why the step just laid was refused. Under a held hand it joins its step as it lifts; the file is written by the host's
/// next flush, never before the frame.
fn settled(st: &mut State) -> Option<String> {
    if !st.store.holding() {
        st.store.release();
    }
    st.store.failure.take()
}

/// Whether `s` stands where the bar's reset lays it.
fn rests(s: &PipelineSettings) -> bool {
    *s == oni_core::parameters::reset_blank(s)
}

/// Every control of the panel on either settings whose value differs between them, in the panel's order; else one
/// change named `named`, the turn or the mirror the step moved, or the edits.
fn changes(before: Option<&PipelineSettings>, after: Option<&PipelineSettings>, named: Option<String>) -> Vec<Change> {
    let moved = |p: &Param, b: &PipelineSettings, a: &PipelineSettings| match &p.control {
        oni_params::Control::Slider(k) => k.knob.get(b) != k.knob.get(a),
        oni_params::Control::Choice(c) => (c.chosen)(b) != (c.chosen)(a),
        oni_params::Control::Keys => keys(p, b).iter().map(|k| k.pressed).ne(keys(p, a).iter().map(|k| k.pressed)),
        oni_params::Control::Drawn(_) => false,
    };
    let (Some(b), Some(a)) = (before, after) else {
        return vec![Change { id: None, label: named.unwrap_or_else(|| tr("Edits").to_string()) }];
    };
    let mut controls: Vec<Change> = Vec::new();
    for p in oni_params::all().iter().filter(|p| (reached(p, b) || reached(p, a)) && moved(p, b, a)) {
        let (id, label) = field::shown_as(p, a);
        // What the square holds moves as one control.
        if controls.iter().all(|c| c.id.as_ref() != Some(&id)) {
            controls.push(Change { id: Some(id), label: label.to_string() });
        }
    }
    if !controls.is_empty() {
        return controls;
    }
    let (gb, ga) = (&b.geometry, &a.geometry);
    let label = match named {
        Some(label) => label,
        None if gb.quarter_turns != ga.quarter_turns => tr("Rotate").to_string(),
        None if gb.mirrored != ga.mirrored => tr("Mirror Horizontally").to_string(),
        None if b.corrections != a.corrections => tr("De-dust").to_string(),
        None => tr("Edits").to_string(),
    };
    vec![Change { id: None, label }]
}
