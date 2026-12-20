//! The phone's panel: the parameters of the Roll and Colour tabs a finger reaches, laid from `oni_params` as the
//! desktop's panel is, each edit a command of the one store.

use crate::roll::Reader;
use crate::{Core, Done, failed};
use oni_core::command::{Command, Each};
use oni_i18n::{Language, tr};
use oni_params::{Automation, Param, Prefs, Tab};
use oni_settings::PipelineSettings;
use std::sync::Arc;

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
    fn of(k: &oni_params::control::Slider, s: &PipelineSettings, stored: f32, rest: f32, language: oni_i18n::Language) -> Readout {
        Readout::by(k, s, stored, rest, |v| k.figure(v, None, language))
    }

    /// The same at one more place, as a slow, fine move shows it.
    fn fine(k: &oni_params::control::Slider, s: &PipelineSettings, stored: f32, rest: f32, language: oni_i18n::Language) -> Readout {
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
    Switch {
        id: String,
        label: String,
        on: bool,
        idle: bool,
        idle_reason: Option<Idle>,
        at_rest: bool,
        departed: bool,
    },
    Keys {
        id: String,
        label: String,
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
}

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
    Prefs { base_radius: oni_measure::pipette::radius(oni_measure::roll::BASE_RADIUS), ..Prefs::default() }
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
/// and the fresh frame's (the roll's frame before any edit, what the modes laid), a choice, switch or key off the latter.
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
        oni_params::Control::Switch(w) => {
            let departed = (w.on)(s) != (w.rest)(s);
            Control::Switch { id, label, on: (w.on)(s), idle, idle_reason, at_rest: !departed, departed }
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
            let Some(c) = control(p, s) else { continue };
            let (tab, name, roll) = (tr(p.tab.label_on(s)).to_string(), worded(oni_i18n::current(), p.block).to_string(), roll_wide(p));
            let frame = p.tab == Tab::Crop;
            match blocks.last_mut() {
                Some(b) if b.name == name && b.tab == tab && b.roll == roll => b.controls.push(c),
                _ => blocks.push(Block { tab, caps: caps(&name), name, controls: vec![c], roll, frame }),
            }
        }
        Ok(blocks)
    }

    /// A finger lands on a control: what it moves, choices and switches included, is one step, recorded as it lifts.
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
        drop(st);
        self.draw();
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
    /// fresh frame holds, a switch on its rest; a hand's gesture held is let go with it.
    pub fn rest_control(&self, id: String) -> Done<()> {
        let p = param(&id)?;
        let mut st = self.lock();
        let s = st.settings().clone();
        let command = match &p.control {
            oni_params::Control::Slider(k) => setting(&mut st, k, k.rest.of(k.knob, &s, oni_core::auto::Modes::current()))?,
            oni_params::Control::Choice(c) => c.taken((c.chosen)(&oni_core::compare::reference(&s))),
            oni_params::Control::Switch(w) => w.turned((w.rest)(&s)),
            _ => return Err(failed(tr("This control has no rest."))),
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

    pub fn switch(&self, id: String, on: bool) -> Done<()> {
        let p = param(&id)?;
        let oni_params::Control::Switch(w) = &p.control else {
            return Err(failed(tr("Not a switch.")));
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
            // A command under a held hand joins its step as it lifts; the file is written by the host's next flush,
            // never before the frame.
            if !st.store.holding() {
                st.store.release();
            }
            st.store.failure.take()
        };
        self.draw();
        if let Some(why) = refused {
            self.screens.refuse(why);
        }
    }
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
    fn each_channels_gain_is_the_photos_own_effect_and_the_flat_field_the_rolls() {
        let of = |id| roll_wide(oni_params::get(id).expect("a parameter"));
        assert!(["filtration.red", "filtration.green", "filtration.blue", "stretch.red", "stretch.green", "stretch.blue"].into_iter().all(|id| !of(id)));
        // Twin: the rest of the Roll tab and the stock stay the roll's.
        assert!(of("flat.amount") && of("highlights.ceiling") && of("film.stock"));
    }

    #[test]
    fn a_straightened_frame_shrinks_to_the_photo_and_grows_back_without_ratcheting() {
        use oni_settings::{cg::Rect, frame::Geometry};
        let image = (6000.0, 4000.0);
        let flat = Geometry::default();
        let turned = straight(&flat, 20.0, image);
        assert_eq!(turned.angle, 20.0);
        assert!(turned.crop.width < 1.0 && turned.crop.height < 1.0, "{:?}", turned.crop);
        // Turned on from 20°, the frame is the one turned from the whole photo: no shrink on a shrink.
        assert_eq!(straight(&turned, 10.0, image).crop, straight(&flat, 10.0, image).crop);
        assert_eq!(straight(&turned, 0.0, image).crop, Rect::UNIT);
        // Twin: a frame cropped by hand is no fit of the phone's, kept and fitted where it stands.
        let cropped = Geometry { crop: Rect { x: 0.3, y: 0.3, width: 0.4, height: 0.4 }, ..flat };
        assert_eq!(straight(&cropped, 0.0, image).crop, cropped.crop);
        assert_ne!(straight(&straight(&cropped, 5.0, image), 0.0, image).crop, Rect::UNIT);
    }

    /// Every slider the panel lays on a negative's and a digital photo's settings.
    fn sliders() -> Vec<(&'static oni_params::control::Slider, PipelineSettings)> {
        let negative = PipelineSettings { mode: oni_settings::ConversionMode::Negative, ..PipelineSettings::default() };
        [PipelineSettings::default(), negative]
            .into_iter()
            .flat_map(|s| oni_params::all().iter().filter(|p| reached(p, &s)).filter_map(Param::slider).map(|k| (k, s.clone())).collect::<Vec<_>>())
            .collect()
    }

    #[test]
    fn a_readout_s_box_holds_its_value_anywhere_on_its_track() {
        let (all, chars) = (sliders(), |v: &str| v.chars().count());
        assert!(all.len() > 20, "{} sliders", all.len());
        for language in [oni_i18n::Language::English, oni_i18n::Language::French] {
            for (k, s) in &all {
                let rest = k.rest.of(k.knob, s, oni_core::auto::Modes::current());
                for i in 0..64 {
                    let stored = k.at(s, i as f32 / 63.0);
                    let read = Readout::of(k, s, stored, rest, language);
                    assert!(chars(&read.value) <= chars(&read.widest), "{:?} {language:?}: {} past {}", k.knob, read.value, read.widest);
                }
            }
        }
        // Twin: the rest's digits alone are narrower than a signed end's on Exposure.
        let exposure = param("lighting.exposure").unwrap().slider().unwrap();
        let s = PipelineSettings::default();
        let rest = exposure.rest.of(exposure.knob, &s, oni_core::auto::Modes::current());
        let low = Readout::of(exposure, &s, exposure.travel(&s).0, rest, oni_i18n::Language::English);
        assert!(chars(&exposure.figure(rest, None, oni_i18n::Language::English).value) < chars(&low.value));
    }

    #[test]
    fn a_readout_reads_at_rest_on_its_rest_alone() {
        let english = oni_i18n::Language::English;
        for (k, s) in sliders() {
            let rest = k.rest.of(k.knob, &s, oni_core::auto::Modes::current());
            assert!(Readout::of(k, &s, rest, rest, english).at_rest, "{:?}", k.knob);
            let up = k.shown_steps(&s, rest, 1);
            let off = if up == rest { k.shown_steps(&s, rest, -1) } else { up };
            assert!(!Readout::of(k, &s, off, rest, english).at_rest, "{:?} one notch off at {off}", k.knob);
        }
        // Twin: a thousandth of a stop moves Exposure's value, not what it reads.
        let exposure = param("lighting.exposure").unwrap().slider().unwrap();
        let s = PipelineSettings::default();
        let rest = exposure.rest.of(exposure.knob, &s, oni_core::auto::Modes::current());
        assert!(Readout::of(exposure, &s, rest + 0.001, rest, english).at_rest);
    }

    #[test]
    fn a_block_s_capitals_keep_its_accents() {
        let lighting = oni_i18n::translated(oni_i18n::Language::French, "Lighting", None).expect("French");
        assert_eq!(lighting, "Lumière");
        assert_eq!(caps(lighting), "LUMIÈRE");
        // Twin: capitals cased as ASCII lose the accent's capital.
        assert_ne!(lighting.to_ascii_uppercase(), "LUMIÈRE");
    }

    /// Each control of the panel by its id, whether it is departed, its keys' too.
    fn departures(core: &Core) -> Vec<(String, bool)> {
        let mut all = Vec::new();
        for c in core.panel().expect("a panel").into_iter().flat_map(|b| b.controls) {
            match c {
                Control::Slider { id, departed, keys, .. } => {
                    all.push((id, departed));
                    all.extend(keys.into_iter().map(|k| (k.id, k.departed)));
                }
                Control::Choice { id, departed, .. } | Control::Switch { id, departed, .. } => all.push((id, departed)),
                Control::Keys { id, departed, keys, .. } => {
                    all.push((id, departed));
                    all.extend(keys.into_iter().map(|k| (k.id, k.departed)));
                }
            }
        }
        all
    }

    fn departed(core: &Core, id: &str) -> bool {
        departures(core).into_iter().any(|(i, d)| i == id && d)
    }

    #[test]
    fn every_control_departs_by_its_own_command_and_comes_back_with_the_undo() {
        let Some((root, core)) = crate::roll::tests::prepared("departed") else {
            return crate::skipped("SKIPPED departed: no device or nothing read");
        };
        core.open_photo(0).expect("a prepared photo");
        core.reset();
        let fresh = departures(&core);
        assert!(fresh.len() > 10 && fresh.iter().all(|(_, d)| !d), "{fresh:?}");
        // A slider set, then laid back on its rest by a double tap.
        core.set_slider("lighting.exposure".into(), 0.8).expect("a slider");
        core.end_gesture();
        assert!(departed(&core, "lighting.exposure"));
        core.undo();
        assert!(!departed(&core, "lighting.exposure"), "the undo lays it back");
        core.set_slider("lighting.exposure".into(), 0.3).expect("a slider");
        core.rest_slider("lighting.exposure".into()).expect("a rest");
        assert!(!departed(&core, "lighting.exposure"), "a double tap lays it on its rest");
        // A choice on another option, and a switch turned.
        let panel = core.panel().expect("a panel");
        let controls: Vec<&Control> = panel.iter().flat_map(|b| &b.controls).collect();
        let choice = controls.iter().find_map(|c| match c {
            Control::Choice { id, options, chosen, idle: false, .. } => options.iter().find(|o| o.key != *chosen).map(|o| (id.clone(), o.key.clone())),
            _ => None,
        });
        let (id, key) = choice.expect("a choice of two options");
        core.choose(id.clone(), key).expect("a choice");
        assert!(departed(&core, &id), "{id}");
        core.undo();
        assert!(!departed(&core, &id), "{id} after the undo");
        let switch = controls.iter().find_map(|c| match c {
            Control::Switch { id, on, idle: false, .. } => Some((id.clone(), *on)),
            _ => None,
        });
        if let Some((id, on)) = switch {
            core.switch(id.clone(), !on).expect("a switch");
            assert!(departed(&core, &id), "{id}");
            core.undo();
            assert!(!departed(&core, &id), "{id} after the undo");
        }
        // A key the fresh frame leaves unpressed, pressed.
        let key = controls.iter().find_map(|c| match c {
            Control::Keys { keys, .. } | Control::Slider { keys, .. } => keys.iter().find(|k| !k.pressed).map(|k| k.id.clone()),
            _ => None,
        });
        let id = key.expect("a key the fresh frame leaves unpressed");
        core.press(id.clone()).expect("a press");
        assert!(departed(&core, &id), "{id}");
        core.undo();
        assert!(!departed(&core, &id), "{id} after the undo");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_fine_readout_reads_one_more_place_in_the_app_s_language() {
        let exposure = param("lighting.exposure").unwrap().slider().unwrap();
        let s = PipelineSettings::default();
        let french = oni_i18n::Language::French;
        assert_eq!(Readout::fine(exposure, &s, -0.482, 0.0, french).value, "−0,482");
        // Twin: the plain readout stops a place short.
        assert_eq!(Readout::of(exposure, &s, -0.482, 0.0, french).value, "−0,48");
    }

    #[test]
    fn a_choice_is_retouched_once_a_value_it_lays_moves() {
        let p = param("tone.paper").unwrap();
        let oni_params::Control::Choice(c) = &p.control else { panic!("a choice") };
        let base = PipelineSettings { mode: oni_settings::ConversionMode::Negative, ..PipelineSettings::default() };
        let key = (c.options)(&base, prefs()).into_iter().rev().find_map(|e| e.key).expect("a paper");
        let papered = (c.choose)(&base, Some(key));
        let retouched = |s: &PipelineSettings| match control(p, s) {
            Some(Control::Choice { retouched, chosen, .. }) => (retouched, chosen),
            _ => panic!("a choice"),
        };
        assert_eq!(retouched(&papered), (false, Some(key.to_string())));
        let compression = param("tone.compression").unwrap().slider().unwrap();
        let now = compression.position(&papered, compression.knob.get(&papered));
        let moved = moved("tone.compression", &papered, if now > 0.5 { 0.1 } else { 0.9 });
        // Twin: the paper still chosen, its compression moved by hand.
        assert_eq!(retouched(&moved), (true, Some(key.to_string())));
        // Every option of every choice, freshly taken, is no retouch.
        for p in oni_params::all() {
            let oni_params::Control::Choice(c) = &p.control else { continue };
            for s in [PipelineSettings::default(), base.clone()] {
                for e in (c.options)(&s, prefs()) {
                    let taken = (c.choose)(&s, e.key);
                    if let Some(Control::Choice { retouched, .. }) = control(p, &taken) {
                        assert!(!retouched, "{} {:?}", p.id, e.key);
                    }
                }
            }
        }
    }

    #[test]
    fn a_control_rests_by_its_id_one_step() {
        let Some((root, core)) = crate::roll::tests::prepared("rest-control") else {
            return crate::skipped("SKIPPED the rest: no device or nothing read");
        };
        core.open_photo(0).expect("a prepared photo");
        core.begin_gesture();
        core.set_slider("lighting.exposure".into(), 0.8).expect("a slider");
        core.end_gesture();
        assert!(departed(&core, "lighting.exposure"));
        // Past the history's join window, as a hand's double tap comes after its drag.
        std::thread::sleep(std::time::Duration::from_millis(500));
        core.rest_control("lighting.exposure".into()).expect("a rest");
        assert!(!departed(&core, "lighting.exposure"), "on its rest");
        assert!(!core.lock().store.holding());
        core.undo();
        assert!(departed(&core, "lighting.exposure"), "one step undoes it");
        let switch = core.panel().unwrap().into_iter().flat_map(|b| b.controls).find_map(|c| match c {
            Control::Switch { id, on, idle: false, .. } => Some((id, on)),
            _ => None,
        });
        if let Some((id, on)) = switch {
            core.switch(id.clone(), !on).expect("a switch");
            core.rest_control(id.clone()).expect("a rest");
            assert!(!departed(&core, &id), "{id}");
        }
        // Twin: keys have no rest of their own.
        let keys = core.panel().unwrap().into_iter().flat_map(|b| b.controls).find_map(|c| match c {
            Control::Keys { id, .. } => Some(id),
            _ => None,
        });
        if let Some(id) = keys {
            assert!(core.rest_control(id).is_err());
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_switch_departs_once_turned_off_its_rest() {
        let p = oni_params::all().iter().find(|p| matches!(p.control, oni_params::Control::Switch(_))).expect("a switch");
        let oni_params::Control::Switch(w) = &p.control else { unreachable!() };
        let s = PipelineSettings::default();
        let read = |s: &PipelineSettings| match control(p, s) {
            Some(Control::Switch { departed, at_rest, .. }) => (departed, at_rest),
            _ => panic!("a switch"),
        };
        let rested = (w.set)(&s, (w.rest)(&s));
        assert_eq!(read(&rested), (false, true));
        // Twin: turned the other way it stands off its rest.
        assert_eq!(read(&(w.set)(&s, !(w.rest)(&s))), (true, false));
    }

    #[test]
    fn a_photo_rests_where_the_reset_lays_it() {
        let Some((root, core)) = crate::roll::tests::prepared("rested") else {
            return crate::skipped("SKIPPED rested: no device or nothing read");
        };
        assert!(!core.rested(), "no photo open");
        core.open_photo(0).expect("a prepared photo");
        core.reset();
        assert!(core.rested());
        core.set_slider("lighting.exposure".into(), 0.8).expect("a slider");
        core.end_gesture();
        // Twin: one slider moved is something a reset would change.
        assert!(!core.rested());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_scanned_negative_lays_the_flat_field_block() {
        let negative = PipelineSettings { mode: oni_settings::ConversionMode::Negative, ..PipelineSettings::default() };
        let laid = |s: &PipelineSettings| oni_params::all().iter().filter(|p| reached(p, s)).any(|p| p.block == "Flat-Field");
        assert!(laid(&negative), "its amount reached, idle until a mask is laid");
        // Twin: the curves stay on the desktop whatever the photo.
        assert!(!oni_params::all().iter().filter(|p| reached(p, &negative)).any(|p| p.block == "Curves"));
    }

    #[test]
    fn the_phone_names_the_flat_field_its_own_way_and_the_desktop_keeps_its_word() {
        let french = Language::French;
        assert_eq!(worded(french, "Flat-Field"), "Photo de la lumière seule");
        assert_eq!(worded(french, "Available with a flat-field"), "Disponible avec une photo de la lumière seule");
        assert_eq!(oni_i18n::translated(french, "Flat-Field", None), Some("Flat-field"), "the desktop keeps its word");
        assert_eq!(oni_i18n::translated(french, "Available with a flat-field", None), Some("Disponible avec un flat-field"));
        assert_eq!(worded(Language::Spanish, "Flat-Field"), "Foto de la luz sola");
        assert_eq!(worded(Language::English, "Flat-Field"), "Flat-Field");
        // Twin: a text the phone words as the desktop does falls through to the shared catalogue, not to English.
        assert_eq!(worded(french, "Lighting"), "Lumière");
        assert_ne!(worded(french, "Flat-Field"), oni_i18n::translated(french, "Flat-Field", None).unwrap());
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
        assert_eq!(why.map(|w| (w.said, w.prepare)), Some((worded(oni_i18n::current(), "Available with a flat-field").to_string(), Some(PrepareStep::FlatField))));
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
