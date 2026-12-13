//! The interface's motion: its paces and curves, a value easing toward its aim from wherever it shows, a spring keeping
//! its speed when turned back, and the clock they all read, which a check may hold still.

mod spring;
#[cfg(test)]
mod tests;

pub use spring::Spring;

use gpui::{IntoElement, Styled, canvas};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// How long a motion takes, and whether Reduce Motion stills it: what moves only to show a change stands still under
/// it, what answers the hand keeps its pace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pace {
    length: Duration,
    stilled: bool,
}

const fn kept(ms: u64) -> Pace {
    Pace { length: Duration::from_millis(ms), stilled: false }
}

const fn stilled(ms: u64) -> Pace {
    Pace { length: Duration::from_millis(ms), stilled: true }
}

impl Pace {
    /// Its length now: none under Reduce Motion where it stills.
    pub fn get(self) -> Duration {
        self.under(self.stilled && reduced())
    }

    /// Its length whatever the system asks.
    pub const fn full(self) -> Duration {
        self.length
    }

    fn under(self, reduced: bool) -> Duration {
        if self.stilled && reduced { Duration::ZERO } else { self.length }
    }
}

/// A chevron turning, a tool's ring, a tip, a medal, a preset's card.
pub const QUICK: Pace = kept(140);
/// A hidden column sliding out, or peeking from its edge as the pointer nears it, on `OUT`.
pub const REVEAL: Pace = stilled(150);
/// A menu or a popover opening out of its anchor.
pub const POP: Pace = stilled(160);
/// An overlay, a sheet or a notice, coming in, and leaving faster.
pub const OVERLAY_IN: Pace = stilled(220);
pub const OVERLAY_OUT: Pace = stilled(160);
/// The editor walking to a neighbour, on `FIRM`.
pub const WALK: Pace = stilled(200);
/// A pane taken from the tab bar sliding in from the side the tabs were crossed.
pub const PANE: Pace = stilled(220);
/// The tab pill and a switch's knob, on `LIVELY`.
pub const GRAB: Pace = kept(220);
/// A progress bar reaching each new fraction, on `EASE_OUT`.
pub const PROGRESS: Pace = stilled(240);
/// A photo's render dissolving in over the preview that stood for it.
pub const DISSOLVE_IN: Pace = stilled(240);
/// A gallery tile and the photo's own picture trading places in the tile, as a flight sets off from it or lands in it.
pub const CROSS_FADE: Pace = stilled(150);
/// A slider's value arriving from elsewhere.
pub const SETTLE: Pace = kept(380);
/// A part of the window travelling to its new place, a block folding, on `WEIGHTED`.
pub const TRAVEL: Pace = stilled(420);
/// A frame of the roll dissolving in under a scrub.
pub const DISSOLVE: Pace = kept(67);
/// The tip's wait before it shows.
pub const TIP_DELAY: Pace = kept(1000);
/// A progress that cannot count: its segment's way across, then back.
pub const SWEEP: Pace = kept(1200);
/// A pass's chip stepping aside for the one a hand carries, on `EASE_OUT`.
pub const SLIDE: Pace = kept(200);
/// A knob growing under the hand, on `EASE_OUT_BACK`.
pub const RISE: Pace = kept(120);
/// A key going down on `SINKING`, coming up on `RISING`, and held down `HOLD` at least however short the tap.
pub const PRESS: Pace = kept(100);
pub const RELEASE: Pace = kept(20);
pub const HOLD: Pace = kept(140);

/// How a motion runs to its aim: a CSS cubic Bézier through two control points over its pace, or Slint's spring of a
/// bounce, whose natural period is the pace, damped 1 − bounce, running on until it settles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curve {
    Bezier(f32, f32, f32, f32),
    Spring(f32),
}

pub const LINEAR: Curve = Curve::Bezier(0.0, 0.0, 1.0, 1.0);
pub const EASE: Curve = Curve::Bezier(0.25, 0.1, 0.25, 1.0);
pub const EASE_OUT: Curve = Curve::Bezier(0.0, 0.0, 0.58, 1.0);
pub const EASE_OUT_BACK: Curve = Curve::Bezier(0.34, 1.56, 0.64, 1.0);
/// Starts at once and settles softly into place.
pub const OUT: Curve = Curve::Bezier(0.16, 1.0, 0.3, 1.0);
/// A key's press, at the bottom almost at once, and its release.
pub const SINKING: Curve = Curve::Bezier(0.0, 0.0, 0.0, 1.0);
pub const RISING: Curve = Curve::Bezier(0.79, 0.03, 0.43, 1.0);
/// A hair of give, keeping its speed when a gesture turns it back midway; no give; the tab pill's lively one.
pub const WEIGHTED: Curve = Curve::Spring(0.1);
pub const FIRM: Curve = Curve::Spring(0.0);
pub const LIVELY: Curve = Curve::Spring(0.38);

/// A Bézier's share of the way at `u` of its pace: `u` found on x by Newton's steps, by halving where they stall.
fn bezier((x1, y1, x2, y2): (f32, f32, f32, f32), u: f32) -> f32 {
    if u <= 0.0 {
        return 0.0;
    }
    if u >= 1.0 {
        return 1.0;
    }
    let along = |a: f32, b: f32, t: f32| 3.0 * (1.0 - t) * (1.0 - t) * t * a + 3.0 * (1.0 - t) * t * t * b + t * t * t;
    let slope = |a: f32, b: f32, t: f32| 3.0 * (1.0 - t) * (1.0 - t) * a + 6.0 * (1.0 - t) * t * (b - a) + 3.0 * t * t * (1.0 - b);
    let mut t = u;
    for _ in 0..8 {
        let off = along(x1, x2, t) - u;
        if off.abs() < 1e-6 && (0.0..=1.0).contains(&t) {
            return along(y1, y2, t);
        }
        let d = slope(x1, x2, t);
        if d.abs() < 1e-6 {
            break;
        }
        t -= off / d;
    }
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..32 {
        t = (lo + hi) / 2.0;
        if along(x1, x2, t) < u { lo = t } else { hi = t }
    }
    along(y1, y2, t)
}

/// A value easing toward its aim: aimed elsewhere it sets off from where it shows, a spring keeping its speed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tween {
    from: f32,
    to: f32,
    since: Option<Instant>,
    pace: f32,
    curve: Curve,
    /// Units a second as it set off, and the seconds it takes to arrive.
    speed: f32,
    lasts: f32,
}

impl Tween {
    pub const fn at_rest(v: f32) -> Self {
        Tween { from: v, to: v, since: None, pace: 0.0, curve: LINEAR, speed: 0.0, lasts: 0.0 }
    }

    /// Aims at `to` from where it shows at `now`, over `pace` on `curve`; the same aim again changes nothing, and no
    /// pace lays it there at once.
    pub fn aim(&mut self, to: f32, pace: Duration, curve: Curve, now: Instant) {
        if to == self.to {
            return;
        }
        if pace.is_zero() {
            *self = Self::at_rest(to);
            return;
        }
        let (from, speed) = (self.at(now), self.speed(now));
        let pace = pace.as_secs_f32();
        let lasts = match curve {
            Curve::Bezier(..) => pace,
            Curve::Spring(bounce) => Spring::of(pace, bounce).settles(-1.0, relative(speed, to - from)) as f32,
        };
        *self = Tween { from, to, since: Some(now), pace, curve, speed, lasts };
    }

    pub fn at(&self, now: Instant) -> f32 {
        self.travel(now).map_or(self.to, |(share, _)| self.from + (self.to - self.from) * share)
    }

    pub fn moving(&self, now: Instant) -> bool {
        self.travel(now).is_some()
    }

    /// Units a second at `now`: a spring's, which a new aim carries on; a Bézier sets off again from still.
    fn speed(&self, now: Instant) -> f32 {
        self.travel(now).map_or(0.0, |(_, rate)| rate * (self.to - self.from))
    }

    /// Its share of the way and that share's rate a second at `now`, none once arrived.
    fn travel(&self, now: Instant) -> Option<(f32, f32)> {
        let t = now.saturating_duration_since(self.since?).as_secs_f32();
        if t >= self.lasts {
            return None;
        }
        Some(match self.curve {
            Curve::Bezier(x1, y1, x2, y2) => (bezier((x1, y1, x2, y2), t / self.pace), 0.0),
            Curve::Spring(bounce) => {
                let (x, v) = Spring::of(self.pace, bounce).travel(-1.0, relative(self.speed, self.to - self.from), f64::from(t));
                (1.0 + x as f32, v as f32)
            }
        })
    }
}

/// A speed in shares of a travel `delta` long.
fn relative(speed: f32, delta: f32) -> f64 {
    if delta == 0.0 { 0.0 } else { f64::from(speed / delta) }
}

/// A value shown now, and whether it still moves, asking the window for the next frame while it does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub at: f32,
    pub moving: bool,
}

impl Shown {
    /// What asks the next frame, laid among an element's children while the value moves.
    pub fn frames(self) -> Option<impl IntoElement> {
        self.moving.then(next_frame)
    }
}

thread_local! {
    static SHOWN: RefCell<HashMap<String, Tween>> = RefCell::new(HashMap::new());
    static HELD: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Where `key`'s value shows now, easing toward `to` over `pace` on `curve` from wherever it showed; seen the first
/// time, it stands at `to`. A key names one value across the whole interface.
pub fn eased(key: &str, to: f32, pace: Pace, curve: Curve) -> Shown {
    let now = now();
    SHOWN.with(|s| {
        let mut shown = s.borrow_mut();
        if !shown.contains_key(key) {
            shown.insert(key.to_owned(), Tween::at_rest(to));
        }
        let Some(tween) = shown.get_mut(key) else { return Shown { at: to, moving: false } };
        tween.aim(to, pace.get(), curve, now);
        Shown { at: tween.at(now), moving: tween.moving(now) }
    })
}

/// `key`'s value forgotten, so its next showing stands at its own value, eased from nothing earlier.
pub fn forget(key: &str) {
    SHOWN.with(|s| s.borrow_mut().remove(key));
}

/// An invisible element asking its window for the next frame: laid only while a motion runs.
pub fn next_frame() -> impl IntoElement {
    canvas(|_, _, _| {}, |_, (), window, _| window.request_animation_frame()).absolute()
}

/// The motions' clock: the system's, or the moment a check holds it at.
pub fn now() -> Instant {
    HELD.get().unwrap_or_else(Instant::now)
}

/// Holds every motion at `at`, so a check reads a frame at the very moment it names; none lets the clock run again.
#[cfg(test)]
pub fn hold(at: Option<Instant>) {
    HELD.set(at);
}

/// The time since the interface's first motion, on the motions' clock: what loops reads its phase there.
pub fn since_start() -> Duration {
    static START: OnceLock<Instant> = OnceLock::new();
    now().saturating_duration_since(*START.get_or_init(Instant::now))
}

/// Where a motion going there and back over `pace` each way stands now, 0 to 1, easing at both ends.
pub fn sweep(pace: Pace) -> f32 {
    swept(since_start().as_secs_f32() / pace.full().as_secs_f32())
}

/// A cosine there and back, `t` in paces: at 0 on the even ones, at 1 on the odd.
fn swept(t: f32) -> f32 {
    (1.0 - (t * std::f32::consts::PI).cos()) / 2.0
}

/// The system's Reduce Motion, read at the first motion.
pub fn reduced() -> bool {
    static REDUCED: OnceLock<bool> = OnceLock::new();
    *REDUCED.get_or_init(oni_engine::system::reduce_motion)
}
