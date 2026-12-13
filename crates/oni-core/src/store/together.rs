//! Edit Together: the frames beside the open one take each step it takes, a move by its distance from
//! each one's own value, a rest at each one's own; what a roll shares goes on from each frame to its roll.

use super::*;
use crate::command::Each;
use crate::fields::{Field, FieldSet};
use crate::knob::Knob;
use super::deferred::Transform;
use oni_settings::settings::roll_settings::Field as Shared;

/// What the open frame took during a step, as each frame together takes it.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Took {
    /// A knob the hand moved, by the open frame's distance.
    Moved(Knob, f32),
    /// A knob set at a value, a double click's rest.
    Set(Knob, f32),
    /// A structured edit, from the first settings to the last: the values it moved, leaf by leaf.
    Wrote(Box<PipelineSettings>, Box<PipelineSettings>),
    /// A structured edit laid whole, a curve drawn: the fields it moved, as the open frame holds them, on every frame.
    Laid(FieldSet, Box<PipelineSettings>),
    /// An edit read off each frame's own settings.
    Each(Each),
    /// The film type, each frame carrying its own values on rest, or none where the mode does not reach.
    Mode(ConversionMode),
}

/// The frames edited with the open one, in their order, each one's settings as last written, and
/// the step under way, laid on them until it is recorded; `generation` counts what they held.
#[derive(Default)]
pub(super) struct Together {
    pub(super) paths: Vec<String>,
    held: Vec<PipelineSettings>,
    /// Whether each one's sidecar takes a write: one that does not is read again by every step, which leaves it alone.
    takes: Vec<bool>,
    /// Each one's original as it was read, which its writes are made over.
    stamps: Vec<Option<Stamp>>,
    took: Vec<Took>,
    generation: u64,
    /// The last read asked of frames to edit together: its ticket, the store's revision it was asked at, and whether frames
    /// were written at the ask or since, a write that read may have missed.
    asked: (u64, u64, bool),
    /// The last ticket whose read landed: a read is still on its way while it trails `asked`.
    answered: u64,
}

/// A read of frames to edit together, landed.
#[derive(Debug, PartialEq, Eq)]
pub enum Joined {
    Joined,
    /// A gesture's or a roll's writes ran or waited as the frames were read, which may hold what they replace: asked again
    /// once they land.
    Waits,
    /// The store moved since the read, which may have read a frame before a write: read again.
    Moved,
    /// A later read was asked: this one is let go.
    Stale,
}

/// A frame to edit together as its sidecar holds it, and whether that sidecar takes a write: a corrupt or newer one, or
/// one beside an original out of sight, takes none; `stamp` is the original it was read beside.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Joining {
    pub settings: PipelineSettings,
    pub takes: bool,
    pub stamp: Option<Stamp>,
}

/// Each of `paths` as its sidecar holds it, on whichever thread asks.
pub(crate) fn read_together(paths: &[String], mosaic: &(dyn Fn(&Path) -> bool + Sync)) -> Vec<Joining> {
    let read = |p: &String| {
        let stamp = stamp(Path::new(p)).ok_or(sidecar::Error::Unreachable)?;
        sidecar::read(Path::new(p), mosaic(Path::new(p))).map(|l| Joining { takes: l.writable, settings: l.settings, stamp: Some(stamp) })
    };
    paths.iter().map(|p| read(p).unwrap_or_else(|_| Joining { settings: PipelineSettings::default(), takes: false, stamp: None })).collect()
}

impl Together {
    /// The settings the store holds for `path` and the original they were read beside, when it is a frame together whose
    /// sidecar takes a write.
    pub(super) fn held(&self, path: &str) -> Option<(&PipelineSettings, Option<Stamp>)> {
        let at = self.paths.iter().position(|p| p == path)?;
        self.takes.get(at).copied()?.then(|| Some((self.held.get(at)?, *self.stamps.get(at)?)))?
    }

    /// The frames of `paths` take no write until the frames are read again: what the store held of them was dropped.
    pub(super) fn forget(&mut self, paths: &[String]) {
        for (path, takes) in self.paths.iter().zip(&mut self.takes) {
            if paths.contains(path) && std::mem::take(takes) {
                self.generation += 1;
            }
        }
    }

    pub(super) fn follow(&mut self, moved: &dyn Fn(&str) -> Option<String>) {
        for path in &mut self.paths {
            if let Some(to) = moved(path) {
                *path = to;
            }
        }
    }

    /// Settings just written, kept for the frames among them; whether one of them moved.
    pub(super) fn landed(&mut self, written: &Settings) -> bool {
        self.asked.2 |= !written.is_empty();
        let mut moved = false;
        for (path, held) in self.paths.iter().zip(&mut self.held) {
            if let Some(s) = written.get(path).filter(|s| *s != held) {
                *held = s.clone();
                moved = true;
            }
        }
        self.generation += u64::from(moved);
        moved
    }

    /// A command the open frame took, joined to the last of its kind on the same knob, so a drag is one
    /// move however many notches it lands.
    fn took(&mut self, took: Took) {
        match (self.took.last_mut(), took) {
            (Some(Took::Moved(k, by)), Took::Moved(knob, more)) if *k == knob => *by += more,
            (Some(Took::Set(k, at)), Took::Set(knob, value)) if *k == knob => *at = value,
            (Some(Took::Wrote(_, last)), Took::Wrote(_, now)) => *last = now,
            (Some(Took::Laid(fields, last)), Took::Laid(more, now)) => (*fields, *last) = (fields.union(more), now),
            (_, took) => self.took.push(took),
        }
    }
}

/// What the frames of roll `key` share of what moved from `before` to `after`: a slide keeps its own
/// levels and film type, those its Auto levels placed and that make it a slide.
fn shared(key: &RollKey, before: &PipelineSettings, after: &PipelineSettings) -> BTreeSet<Shared> {
    let mut fields = roll_settings::changed(before, after);
    if matches!(key, RollKey::Slides(_)) {
        fields.remove(&Shared::Levels);
        fields.remove(&Shared::Mode);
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

/// The step, the open frame gone to `after` on roll `key`, as the frames together take it: `took` on
/// what no roll shares, and the roll's `fields` by its rule on a frame of that roll.
struct Step<'a> {
    took: &'a [Took],
    after: &'a PipelineSettings,
    key: Option<&'a RollKey>,
    fields: &'a BTreeSet<Shared>,
}

impl Step<'_> {
    fn on_roll(&self, path: &str, frame: &PipelineSettings) -> bool {
        self.key.is_some() && RollKey::of(path, frame).as_ref() == self.key
    }

    /// Whether `field` reaches the frame together at `path` here, the step laying the open frame's `own` values or
    /// values read off each frame: never the frame's own; what a roll shares, on the open frame's roll by that roll's
    /// rule, and on any other roll as read off the frame alone, so no roll takes another's values.
    fn reaches(&self, path: &str, frame: &PipelineSettings, own: bool) -> impl Fn(Field) -> bool {
        let mine = self.on_roll(path, frame);
        let slide = matches!(self.key, Some(RollKey::Slides(_)));
        move |f: Field| match f.family() {
            Family::Frame => false,
            Family::Look => true,
            Family::Roll if mine => slide && slide_owns(f),
            Family::Roll => !own,
        }
    }

    /// The frame together with the step laid.
    fn laid(&self, path: &str, frame: &PipelineSettings) -> PipelineSettings {
        let mine = self.on_roll(path, frame);
        let (theirs, own) = (self.reaches(path, frame, false), self.reaches(path, frame, true));
        let mut out = frame.clone();
        for t in self.took {
            match t {
                Took::Moved(knob, by) if theirs(knob.field()) => out = knob.set(&out, knob.get(&out) + by),
                Took::Set(knob, value) if theirs(knob.field()) => out = knob.set(&out, *value),
                Took::Wrote(was, now) => FieldSet::between(was, now).iter().filter(|f| own(*f)).for_each(|f| f.patch(was, now, &mut out)),
                Took::Laid(fields, now) => fields.iter().filter(|f| own(*f)).for_each(|f| f.carry(now, &mut out)),
                Took::Each(each) => {
                    let next = each.on(path, &out);
                    FieldSet::between(&out, &next).iter().filter(|f| theirs(*f)).for_each(|f| f.carry(&next, &mut out));
                }
                Took::Mode(mode) if theirs(Field::Mode) => out = out.carried(*mode),
                Took::Moved(..) | Took::Set(..) | Took::Mode(_) => {}
            }
        }
        if mine && !self.fields.is_empty() {
            out = rolled(self.fields, self.key.expect("on the roll"), self.after, &out);
        }
        roll_settings::on_own_film(frame, out)
    }
}

impl EditorStore {
    /// The frames edited with the open one, in their order; none for the open frame alone, their settings read here.
    /// False while a roll's writes wait or run and more frames would join.
    pub fn set_together(&mut self, paths: Vec<String>) -> bool {
        let (ticket, mosaic) = self.together_asked();
        let held = read_together(&paths, &*mosaic);
        self.set_together_read(ticket, paths, held) == Joined::Joined
    }

    /// A read of frames to edit together asked, off the host's thread: the step under way recorded first, on the frames
    /// it was taken with, so the frames read hold what it wrote, a hand still down holding on; its ticket and the rule.
    pub(crate) fn together_asked(&mut self) -> (u64, Mosaic) {
        self.settle_under_way();
        let ticket = self.together.asked.0 + 1;
        self.together.asked = (ticket, self.revision, self.deferring());
        (ticket, self.mosaic_rule())
    }

    /// `paths` edited with the open frame, `held` read under `ticket`: laid unless a later read was asked, the store moved
    /// meanwhile, or frames would join while frames were written since the ask or are now: the read may hold what they replace.
    pub(crate) fn set_together_read(&mut self, ticket: u64, paths: Vec<String>, read: Vec<Joining>) -> Joined {
        if ticket != self.together.asked.0 {
            return Joined::Stale;
        }
        self.together.answered = ticket;
        if self.revision != self.together.asked.1 {
            return Joined::Moved;
        }
        if (self.together.asked.2 || self.deferring()) && paths.iter().any(|p| !self.together.paths.contains(p)) {
            return Joined::Waits;
        }
        let (asked, answered, generation) = (self.together.asked, ticket, self.together.generation + 1);
        let (held, (takes, stamps)) = read.into_iter().map(|j| (j.settings, (j.takes, j.stamp))).unzip();
        self.together = Together { paths, held, takes, stamps, took: Vec::new(), generation, asked, answered };
        Joined::Joined
    }

    pub fn together(&self) -> &[String] {
        &self.together.paths
    }

    /// What the frames together hold, counted: it moves as a write reaches one of them or they are read again.
    pub fn together_generation(&self) -> u64 {
        self.together.generation
    }

    /// Whether a frame together that takes writes stands `off` and `each`, read off its own settings, moves it where a step
    /// reaches it: a block's reset key reads the frames beside the open one by the open frame's own rule.
    pub fn together_moved_by(&self, each: &Each, off: impl Fn(&PipelineSettings) -> bool) -> bool {
        let (none, key) = (BTreeSet::new(), self.roll_key());
        let step = Step { took: &[], after: &self.settings, key: key.as_ref(), fields: &none };
        let frames = self.together.paths.iter().zip(&self.together.held).zip(&self.together.takes);
        let moves = |path: &str, held: &PipelineSettings| FieldSet::between(held, &each.on(path, held)).iter().any(step.reaches(path, held, false));
        frames.filter(|(_, takes)| **takes).any(|((path, held), _)| off(held) && moves(path, held))
    }

    /// Each frame together as it shows now: as written, with the step still under the hand laid on it.
    pub fn together_live(&self) -> Vec<(String, PipelineSettings)> {
        let (before, after) = (&self.recorded, &self.settings);
        let key = self.path().and_then(|p| RollKey::of(p, after).or_else(|| RollKey::of(p, before)));
        let fields = key.as_ref().filter(|_| self.roll_touched).map(|k| shared(k, before, after)).unwrap_or_default();
        let step = Step { took: &self.together.took, after, key: key.as_ref(), fields: &fields };
        self.together.paths.iter().zip(&self.together.held).map(|(path, held)| (path.clone(), step.laid(path, held))).collect()
    }

    /// What `command` did to the open frame, which stood at `was`, kept for the frames together.
    pub(super) fn take_together(&mut self, command: &Command, was: &PipelineSettings) {
        let took = match command {
            Command::Step { knob, .. } => Took::Moved(*knob, knob.get(&self.settings) - knob.get(was)),
            Command::Set { knob, value } => Took::Set(*knob, *value),
            Command::Each(each) => Took::Each(each.clone()),
            Command::Mode(mode) => Took::Mode(*mode),
            Command::Write(_) => Took::Laid(FieldSet::between(was, &self.settings), Box::new(self.settings.clone())),
            _ => Took::Wrote(Box::new(was.clone()), Box::new(self.settings.clone())),
        };
        self.together.took(took);
    }

    /// The step under way, handed over once it is recorded.
    pub(super) fn step_taken(&mut self) -> Vec<Took> {
        std::mem::take(&mut self.together.took)
    }

    /// The open frame's step from `before` to `after`, `took` on the frames together but `handled`, with
    /// `roll` what the roll shares on every other frame of it, each sidecar written once; what it wrote.
    pub(super) fn lay_step(&mut self, before: &PipelineSettings, after: &PipelineSettings, took: &[Took], roll: bool, handled: &[String]) -> Written {
        match self.step_planned(before, after, took, roll, handled) {
            Some((reached, transform)) => self.modify(&reached, |p, s| transform(p, s)),
            None => Written::default(),
        }
    }

    /// `lay_step` planned, none read nor written: the frames it reaches and what it lays on each, owning all it reads.
    pub(super) fn step_planned(
        &mut self,
        before: &PipelineSettings,
        after: &PipelineSettings,
        took: &[Took],
        roll: bool,
        handled: &[String],
    ) -> Option<(Vec<String>, Transform)> {
        let path = self.path().map(str::to_string)?;
        let key = RollKey::of(&path, after).or_else(|| RollKey::of(&path, before));
        let fields = key.as_ref().filter(|_| roll).map(|k| shared(k, before, after)).unwrap_or_default();
        let together: Vec<String> = self.together.paths.iter().filter(|p| !handled.contains(p)).cloned().collect();
        let mut reached = if took.is_empty() && fields.is_empty() { Vec::new() } else { together.clone() };
        if let Some(key) = key.as_ref().filter(|_| !fields.is_empty()) {
            reached.extend(self.others_on_roll(key).into_iter().filter(|p| !handled.contains(p)));
        }
        let rolls = match roll {
            true => self.other_rolls(&Step { took, after, key: key.as_ref(), fields: &fields }, &together),
            false => Vec::new(),
        };
        for (k, frame, ..) in &rolls {
            reached.extend(self.members_beside(k, frame).into_iter().filter(|p| !handled.contains(p)));
        }
        if reached.is_empty() {
            return None;
        }
        let (took, after) = (took.to_vec(), after.clone());
        let transform = move |p: &str, loaded: &PipelineSettings| {
            let step = Step { took: &took, after: &after, key: key.as_ref(), fields: &fields };
            let theirs = || rolls.iter().find(|r| RollKey::of(p, loaded).as_ref() == Some(&r.0));
            let out = if together.iter().any(|t| t == p) {
                step.laid(p, loaded)
            } else if step.on_roll(p, loaded) {
                rolled(&fields, key.as_ref().expect("on the roll"), &after, loaded)
            } else if let Some((k, _, laid, shares)) = theirs() {
                rolled(shares, k, laid, loaded)
            } else {
                return None;
            };
            (out != *loaded).then_some(out)
        };
        Some((reached, Box::new(transform)))
    }

    /// Each roll but the open frame's that the frames of `together` stand on, as the step lays the first of them there:
    /// its key, that frame's path and settings, and what the roll shares of the step on it.
    fn other_rolls(&self, step: &Step, together: &[String]) -> Vec<(RollKey, String, PipelineSettings, BTreeSet<Shared>)> {
        let mut out: Vec<(RollKey, String, PipelineSettings, BTreeSet<Shared>)> = Vec::new();
        for (path, held) in self.together.paths.iter().zip(&self.together.held).filter(|(p, _)| together.contains(p)) {
            let laid = step.laid(path, held);
            let Some(key) = RollKey::of(path, &laid).or_else(|| RollKey::of(path, held)) else { continue };
            let fields = shared(&key, held, &laid);
            if Some(&key) != step.key && !fields.is_empty() && out.iter().all(|r| r.0 != key) {
                out.push((key, path.clone(), laid, fields));
            }
        }
        out
    }
}
