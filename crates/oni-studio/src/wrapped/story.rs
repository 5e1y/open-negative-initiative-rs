//! The story's state and its motion on the motions' clock: the strip pulled from frame to frame, each frame told once
//! it reaches the gate, its photo coming out of its flash, the window lit by the scene in the gate, the hold that
//! pulls the next.

use crate::ds::motion::{self, Curve, Tween};
use crate::wrapped::frame::HOLE_PITCH;
use crate::wrapped::reading::Read;
use gpui::RenderImage;
use oni_engine::wrapped::Scene;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The film pulled to the next frame: fast, then a hard stop.
pub const ADVANCE: Duration = Duration::from_millis(320);
const PULL: Curve = Curve::Bezier(0.7, 0.0, 0.15, 1.0);
/// A frame tells itself over this long once in the gate, after most of the pull; then holds until the film is pulled.
pub const TELL: Duration = Duration::from_millis(1500);
const TOLD_AFTER: f32 = 0.7;
pub const HOLD: Duration = Duration::from_secs(6);
/// A photo that lands after its scene was laid comes out of its flash over this long.
pub const EXPOSE: Duration = Duration::from_millis(500);
/// The story coming in, and the window's light turning to the scene in the gate.
pub const ENTER: Duration = Duration::from_millis(400);
/// The film's run through the gate while a year is read, in the frame's units a millisecond.
const RUN: f32 = 0.12;
/// How bright the backdrop's light is on the window around the strip.
const AMBIENT: f32 = 0.34;

/// A pace, none where the system asks for reduced motion.
pub fn paced(length: Duration) -> Duration {
    if motion::reduced() { Duration::ZERO } else { length }
}

/// How far the film has run through the gate in `run`, in the frame's units: none where motion is `reduced`.
pub fn run_along(run: Duration, reduced: bool) -> f32 {
    if reduced { 0.0 } else { (run.as_secs_f32() * 1000.0 * RUN).rem_euclid(HOLE_PITCH * 1000.0) }
}

/// A card being taken: its scene laid alone at `u` points a unit, its corner `at` in the window, in whole points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Card {
    pub scene: usize,
    pub u: f32,
    pub at: (f32, f32),
}

/// A scene's light once its first photo is read: its backdrop and its ink.
#[derive(Clone, Default)]
pub struct Light {
    pub backdrop: Option<Arc<RenderImage>>,
    pub ink: Option<[u8; 3]>,
}

/// The year told: its scenes, the one in the gate, each photo's picture and each scene's light once read.
#[derive(Default)]
pub struct Wrapped {
    pub shown: bool,
    pub reading: bool,
    pub year: i32,
    pub scenes: Vec<Scene>,
    pub at: usize,
    pub pictures: HashMap<String, Arc<RenderImage>>,
    pub lights: Vec<Light>,
    /// Each scene's photos developed as large as it draws them, by scene and slot; those still owed; the showing's
    /// number the prints are developed under.
    pub developed: HashMap<(usize, usize), Arc<RenderImage>>,
    pub owed: HashSet<(usize, usize)>,
    pub showing: usize,
    /// What holds the story on its scene: the space bar, a press held on it, its cards being taken (that taking's
    /// number, nothing moving it), and the card laid for the window's picture.
    pub paused: bool,
    pub pressed: bool,
    pub sharing: Option<usize>,
    pub card: Option<Card>,
    /// How long the scene in the gate held before its run, and since when it runs.
    banked: Duration,
    mark: Option<Instant>,
    /// The story's coming in, where the strip stands in frames, when each frame reached the gate, and when the film
    /// wound back past each, which empties it once it has left.
    entered: Option<Tween>,
    strip: Option<Tween>,
    gated: Vec<Option<Instant>>,
    left: Vec<Option<Instant>>,
    exposure: RefCell<Vec<Option<Tween>>>,
    ambient: RefCell<Vec<Option<Tween>>>,
    /// What was done, said beside the keys; the story told to its end, every card laid out; the scene whose card a
    /// scripted run copied, which a check reads in place of the clipboard.
    pub said: Option<String>,
    pub board: bool,
    pub copied: Option<usize>,
    /// Each photo's settings as the journal last read them, so a rest notes the rows it moved; the last year read.
    pub year_last: HashMap<String, oni_settings::PipelineSettings>,
    pub read: Read,
    /// The story's last move, and the clock a scripted run holds some time past it to take the very frame due.
    moved: Option<Instant>,
    frozen: Option<Duration>,
}

impl Wrapped {
    /// The story shown while `year` is read, the journal's last readings and the last year read kept.
    pub fn reread(&mut self, year: i32) {
        crate::wrapped::developing::stop();
        let (year_last, read) = (std::mem::take(&mut self.year_last), std::mem::take(&mut self.read));
        *self = Wrapped { shown: true, reading: true, year, year_last, read, ..Wrapped::default() };
    }

    /// The story gone, the journal's last readings and the last year read kept: the pictures it held, to drop.
    pub fn close(&mut self) -> Vec<Arc<RenderImage>> {
        crate::wrapped::developing::stop();
        let (year_last, read) = (std::mem::take(&mut self.year_last), std::mem::take(&mut self.read));
        let gone = std::mem::replace(self, Wrapped { year_last, read, ..Wrapped::default() });
        let developed = gone.developed.into_values();
        gone.pictures.into_values().chain(developed).chain(gone.lights.into_iter().filter_map(|l| l.backdrop)).collect()
    }

    /// The story's clock as it is shown: the motions', or the moment a scripted run holds it at; a move is made on
    /// the motions' own.
    pub fn now(&self) -> Instant {
        match (self.frozen, self.moved) {
            (Some(after), Some(moved)) => moved + after,
            _ => motion::now(),
        }
    }

    /// The story's clock held `after` past its last move, or let run again.
    pub fn freeze(&mut self, after: Option<Duration>) {
        self.frozen = after;
    }

    /// Whether a scripted run holds the story's clock.
    pub fn frozen(&self) -> bool {
        self.frozen.is_some()
    }

    /// The story read, laid from its first scene: it comes in from one frame below, paused where motion is reduced.
    pub fn lay(&mut self, scenes: Vec<Scene>, lights: Vec<Light>, now: Instant) {
        (self.gated, self.left) = (vec![None; scenes.len()], vec![None; scenes.len()]);
        (self.scenes, self.lights, self.at, self.reading, self.paused) = (scenes, lights, 0, false, motion::reduced());
        self.exposure.borrow_mut().clear();
        self.ambient.borrow_mut().clear();
        let mut entered = Tween::at_rest(0.0);
        entered.aim(1.0, paced(ENTER), motion::EASE_OUT, now);
        let mut strip = Tween::at_rest(-1.0);
        strip.aim(0.0, paced(ADVANCE), PULL, now);
        (self.entered, self.strip, self.moved) = (Some(entered), Some(strip), Some(now));
        if let Some(first) = self.gated.first_mut() {
            *first = Some(now);
        }
        (self.banked, self.mark) = (Duration::ZERO, None);
        self.rerun(now);
    }

    /// The film pulled to scene `to`: those it winds back past emptied once they have left the gate, those it reaches
    /// told from now unless back before they were emptied, the hold begun again.
    pub fn pull(&mut self, to: usize, now: Instant) {
        let from = self.at;
        if to == from || to >= self.scenes.len() {
            return;
        }
        for gone in self.left.iter_mut().take(from + 1).skip(to + 1) {
            *gone = Some(now);
        }
        for (gate, gone) in self.gated.iter_mut().zip(self.left.iter_mut()).take(to + 1).skip(from + 1) {
            if gone.take().is_none_or(|t| now >= t + paced(ADVANCE)) {
                *gate = Some(now);
            }
        }
        self.strip.get_or_insert(Tween::at_rest(from as f32)).aim(to as f32, paced(ADVANCE), PULL, now);
        (self.at, self.moved) = (to, Some(now));
        (self.banked, self.mark) = (Duration::ZERO, None);
        self.rerun(now);
    }

    /// Whether the film runs by itself: nothing holds it and a scene follows.
    pub fn running(&self) -> bool {
        !self.paused && !self.pressed && self.sharing.is_none() && !self.board && !self.reading && self.at + 1 < self.scenes.len()
    }

    /// The hold banked, or run again, as what holds the story changes.
    pub fn rerun(&mut self, now: Instant) {
        match (self.running(), self.mark) {
            (true, None) => self.mark = Some(now),
            (false, Some(mark)) => (self.banked, self.mark) = (self.banked + now.saturating_duration_since(mark), None),
            _ => {}
        }
    }

    /// How long the scene in the gate has held.
    pub fn held(&self, now: Instant) -> Duration {
        self.banked + self.mark.map_or(Duration::ZERO, |m| now.saturating_duration_since(m))
    }

    /// The story's coming in, 0 to 1.
    pub fn entered(&self, now: Instant) -> f32 {
        self.entered.map_or(1.0, |t| t.at(now))
    }

    /// Where the strip stands, in frames from the first.
    pub fn strip(&self, now: Instant) -> f32 {
        self.strip.map_or(self.at as f32, |t| t.at(now))
    }

    /// How far frame `i` has told itself, 0 to 1: a frame the film has not reached, or has wound back past, is unexposed.
    pub fn told(&self, i: usize, now: Instant) -> f32 {
        let emptied = self.left.get(i).copied().flatten().is_some_and(|t| now >= t + paced(ADVANCE));
        let Some(since) = self.gated.get(i).copied().flatten().filter(|_| !emptied) else { return 0.0 };
        let begun = now.saturating_duration_since(since).as_secs_f32() - paced(ADVANCE).as_secs_f32() * TOLD_AFTER;
        let tell = paced(TELL).as_secs_f32();
        if tell == 0.0 { f32::from(u8::from(begun >= 0.0)) } else { (begun / tell).clamp(0.0, 1.0) }
    }

    /// Scene `i`'s photos out of their flash, 0 to 1: at rest as first read, easing out once they land.
    pub fn exposure(&self, i: usize, exposed: bool, now: Instant) -> f32 {
        aimed(&self.exposure, i, exposed, (paced(EXPOSE), motion::EASE_OUT), now)
    }

    /// Scene `i`'s light on the window around the strip, lit while it is in the gate.
    pub fn ambient(&self, i: usize, now: Instant) -> f32 {
        aimed(&self.ambient, i, i == self.at, (paced(ENTER), motion::LINEAR), now) * AMBIENT
    }

    /// Whether anything of the story still moves at `now`.
    pub fn moving(&self, now: Instant) -> bool {
        let busy = |t: &RefCell<Vec<Option<Tween>>>| t.borrow().iter().flatten().any(|t| t.moving(now));
        let telling = self.gated.iter().zip(&self.left).enumerate().any(|(i, (g, l))| g.is_some() && l.is_none() && self.told(i, now) < 1.0);
        let emptying = self.left.iter().flatten().any(|t| now < *t + paced(ADVANCE));
        let tween = |t: Option<Tween>| t.is_some_and(|t| t.moving(now));
        tween(self.entered) || tween(self.strip) || self.running() || telling || emptying || busy(&self.exposure) || busy(&self.ambient)
    }
}

/// Scene `i`'s tween aimed on or off, standing there the first time it is read.
fn aimed(tweens: &RefCell<Vec<Option<Tween>>>, i: usize, on: bool, (pace, curve): (Duration, Curve), now: Instant) -> f32 {
    let mut tweens = tweens.borrow_mut();
    if tweens.len() <= i {
        tweens.resize(i + 1, None);
    }
    let to = f32::from(u8::from(on));
    let tween = tweens[i].get_or_insert(Tween::at_rest(to));
    tween.aim(to, pace, curve, now);
    tween.at(now)
}

#[cfg(test)]
mod tests;
