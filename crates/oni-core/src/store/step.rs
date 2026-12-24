//! The step under way laid on every frame open alike, each from its own recorded settings: a move by its distance, a
//! rest at its own; what a roll shares goes on from the first of its frames that moved it to the roll's others.

use super::*;
use crate::command::Each;
use crate::fields::{Field, FieldSet};
use crate::knob::Knob;
use super::deferred::Transform;
use oni_settings::settings::roll_settings::Field as Shared;

/// What a command asked of the frames open, as each one takes it.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Took {
    /// A knob the hand moved, by its distance.
    Moved(Knob, f32),
    /// A knob set at a value, a double click's rest.
    Set(Knob, f32),
    /// A structured edit laid whole, a curve drawn on the frame `from`, from `was` to `now`: the fields it moved, as
    /// `now` holds them, on every frame; what a roll shares on the frames of `from`'s roll alone.
    Laid { from: String, was: Box<PipelineSettings>, now: Box<PipelineSettings> },
    /// An edit read off each frame's own settings.
    Each(Each),
    /// The film type, each frame carrying its own values on rest.
    Mode(ConversionMode),
}

/// `took` joined to the last of its kind on the same knob, so a drag is one move however many notches it lands.
pub(super) fn join(steps: &mut Vec<Took>, took: Took) {
    match (steps.last_mut(), took) {
        (Some(Took::Moved(k, by)), Took::Moved(knob, more)) if *k == knob => *by += more,
        (Some(Took::Set(k, at)), Took::Set(knob, value)) if *k == knob => *at = value,
        (Some(Took::Laid { from, now, .. }), Took::Laid { from: source, now: last, .. }) if *from == source => *now = last,
        (Some(Took::Each(each)), Took::Each(next)) if each.renewed_by(&next) => *each = next,
        (_, took) => steps.push(took),
    }
}

/// What the frames of roll `key` share of what moved from `before` to `after`: a slide keeps its own
/// levels and film type, those its Auto levels placed and that make it a slide; a contact sheet its flat-field.
fn shared(key: &RollKey, before: &PipelineSettings, after: &PipelineSettings) -> BTreeSet<Shared> {
    let mut fields = roll_settings::changed(before, after);
    if matches!(key, RollKey::Slides(_)) {
        fields.remove(&Shared::Levels);
        fields.remove(&Shared::Mode);
    }
    if after.sheet.is_some() {
        fields.remove(&Shared::FlatField);
    }
    fields
}

/// The fields a slide keeps of its own beside its roll, those `shared` leaves out: its windows and its film type,
/// a digital photo's film among it.
fn slide_owns(f: Field) -> bool {
    matches!(f, Field::Levels | Field::Mode | Field::InvertedSource | Field::VirtualFilm)
}

/// `frame` taking roll `key`'s `fields` from `after`: each slide keeps its own measured balance, the
/// hand's move landing on it as an offset, a digital photo its film's; a contact sheet takes no second flat-field.
fn rolled(fields: &BTreeSet<Shared>, key: &RollKey, after: &PipelineSettings, frame: &PipelineSettings) -> PipelineSettings {
    let mut out = roll_settings::copied(fields, after, frame);
    if matches!(key, RollKey::Slides(_)) && frame.mode.reads_positive() && fields.contains(&Shared::Gains) {
        let base = |s: &PipelineSettings| s.measured_gains.unwrap_or_default();
        out.gains.stops = std::array::from_fn(|c| base(frame)[c] + after.gains.stops[c] - base(after)[c]);
    }
    out
}

/// The frame at `path`, recorded at `recorded`, with `took` laid; a film it newly takes is placed on its own.
pub(super) fn laid(took: &[Took], path: &str, recorded: &PipelineSettings) -> PipelineSettings {
    let mut out = recorded.clone();
    for t in took {
        match t {
            Took::Moved(knob, by) => out = knob.set(&out, knob.get(&out) + by),
            Took::Set(knob, value) => out = knob.set(&out, *value),
            Took::Laid { from, was, now } if from == path => FieldSet::between(was, now).iter().for_each(|f| f.carry(now, &mut out)),
            Took::Laid { from, was, now } => {
                // A digital photo keeps its own film's gains, windows and dyes, whatever another frame's edit holds.
                let own = out.clone();
                out = roll_settings::on_own_film(&own, laid_beside(from, was, now, path, out));
            }
            Took::Each(each) => out = each.on(path, &out),
            Took::Mode(mode) => out = out.carried(*mode),
        }
    }
    match out.film().map(|f| f.stock) == recorded.film().map(|f| f.stock) {
        true => out,
        false => roll_settings::on_own_film(recorded, out),
    }
}

/// An edit laid whole on `from` reaching the frame at `path`: the look it moved, and on `from`'s roll what the roll
/// shares by its rule; never a frame's own field, nor another roll's.
fn laid_beside(from: &str, was: &PipelineSettings, now: &PipelineSettings, path: &str, mut out: PipelineSettings) -> PipelineSettings {
    let key = RollKey::of(from, now).or_else(|| RollKey::of(from, was));
    let mine = key.is_some() && RollKey::of(path, &out) == key;
    let slide = matches!(key, Some(RollKey::Slides(_)));
    for f in FieldSet::between(was, now).iter() {
        let reaches = match f.family() {
            Family::Look => true,
            Family::Roll => mine && slide && slide_owns(f),
            Family::Frame => false,
        };
        if reaches {
            f.carry(now, &mut out);
        }
    }
    match key.filter(|_| mine) {
        Some(key) => rolled(&shared(&key, was, now), &key, now, &out),
        None => out,
    }
}

/// The roll a frame stands on, its key and its folder: a copy of the roll elsewhere is another.
fn roll_of(path: &str, live: &PipelineSettings, recorded: &PipelineSettings) -> Option<(RollKey, String)> {
    let key = RollKey::of(path, live).or_else(|| RollKey::of(path, recorded))?;
    Some((key, oni_library::paths::parent(path).to_string()))
}

/// What one roll's frames open moved of what it shares: each field as the first of them that moved it holds it.
struct RollStep {
    roll: (RollKey, String),
    from: Vec<(String, PipelineSettings, BTreeSet<Shared>)>,
}

impl RollStep {
    /// The frame at `path`, standing at `live` over `recorded`, taking what the roll's others moved; `None` off this
    /// roll. A contact sheet keeps the flat-field it had, never its roll's.
    fn laid_on(&self, path: &str, live: &PipelineSettings, recorded: &PipelineSettings) -> Option<PipelineSettings> {
        if roll_of(path, live, recorded).as_ref() != Some(&self.roll) {
            return None;
        }
        let others = self.from.iter().filter(|(from, ..)| from != path);
        let mut out = others.fold(live.clone(), |out, (_, after, fields)| rolled(fields, &self.roll.0, after, &out));
        if live.sheet.is_some() && self.from.iter().any(|(.., fields)| fields.contains(&Shared::FlatField)) {
            out.flat_field = recorded.flat_field.clone();
        }
        Some(out)
    }
}

/// The step each roll of the frames that take writes holds, read in the folder's order, a contact sheet last, so no
/// order of opening or of the host's splits a roll; no gain nor window among it where each frame keeps its `own_channels`.
fn roll_steps(frames: &[Frame], own_channels: bool) -> Vec<RollStep> {
    let mut order: Vec<&Frame> = frames.iter().filter(|f| f.takes()).collect();
    order.sort_by_key(|f| (f.live.sheet.is_some(), f.path.as_str()));
    let mut rolls: Vec<RollStep> = Vec::new();
    for f in order {
        let Some(roll) = roll_of(&f.path, &f.live, &f.recorded) else { continue };
        let at = rolls.iter().position(|r| r.roll == roll).unwrap_or_else(|| {
            rolls.push(RollStep { roll, from: Vec::new() });
            rolls.len() - 1
        });
        let step = &mut rolls[at];
        let taken: BTreeSet<Shared> = step.from.iter().flat_map(|(.., fields)| fields.iter().copied()).collect();
        let mut fields: BTreeSet<Shared> = shared(&step.roll.0, &f.recorded, &f.live).difference(&taken).copied().collect();
        fields.retain(|field| !(own_channels && matches!(field, Shared::Gains | Shared::Levels)));
        if !fields.is_empty() {
            step.from.push((f.path.clone(), f.live.clone(), fields));
        }
    }
    rolls.retain(|r| !r.from.is_empty());
    rolls
}

impl EditorStore {
    /// Each frame's gains and windows kept its own from now on, as the phone's panel says: a desktop's hand moves its roll's.
    pub fn keep_channels_apart(&mut self) {
        self.own_channels = true;
    }

    /// `took` joined to the step under way and laid on every frame that takes a hand, each from its own recorded
    /// settings, a hand's holding each roll on one value of what it shares; the fields it moved on any of them.
    pub(super) fn lay_took(&mut self, took: Took, by_hand: bool) -> FieldSet {
        join(&mut self.took, took);
        let was: Vec<PipelineSettings> = self.frames.iter().map(|f| f.live.clone()).collect();
        for frame in self.frames.iter_mut().filter(|f| f.takes()) {
            frame.live = laid(&self.took, &frame.path, &frame.recorded);
        }
        if by_hand {
            self.rolls_held();
        }
        let changed = self.frames.iter().zip(&was).fold(FieldSet::EMPTY, |c, (f, was)| c.union(FieldSet::between(was, &f.live)));
        self.moved(changed);
        changed
    }

    /// The frames open of each roll taking what the others moved of what it shares.
    fn rolls_held(&mut self) {
        for step in roll_steps(&self.frames, self.own_channels) {
            for f in self.frames.iter_mut().filter(|f| f.takes()) {
                if let Some(next) = step.laid_on(&f.path, &f.live, &f.recorded) {
                    f.live = next;
                }
            }
        }
    }

    /// Fields moved on the frames open: what a view reads again, the store's revision bumped.
    pub(super) fn moved(&mut self, changed: FieldSet) {
        if !changed.is_empty() {
            self.pending = self.pending.union(changed);
            self.revision += 1;
        }
    }

    /// Whether an open frame that takes writes stands `off` and `each`, read off its own settings, moves it: a block's
    /// reset key reads every frame open.
    pub fn frames_moved_by(&self, each: &Each, off: impl Fn(&PipelineSettings) -> bool) -> bool {
        let moves = |f: &Frame| !FieldSet::between(&f.live, &each.on(&f.path, &f.live)).is_empty();
        self.frames.iter().filter(|f| f.takes()).any(|f| off(&f.live) && moves(f))
    }

    /// What each roll the open frames stand on holds of their step (`roll_steps`), laid on that roll's frames not open:
    /// the frames it reaches and what it lays on each, none read nor written.
    pub(super) fn roll_planned(&mut self) -> Option<(Vec<String>, Transform)> {
        let rolls = roll_steps(&self.frames, self.own_channels);
        let mut reached = Vec::new();
        for step in &rolls {
            let members = self.members_beside(&step.roll.0, &step.from[0].0);
            reached.extend(members.into_iter().filter(|p| !self.is_open(p)));
        }
        if reached.is_empty() {
            return None;
        }
        let transform = move |p: &str, loaded: &PipelineSettings| {
            let out = rolls.iter().find_map(|step| step.laid_on(p, loaded, loaded))?;
            (out != *loaded).then_some(out)
        };
        Some((reached, Box::new(transform)))
    }
}
