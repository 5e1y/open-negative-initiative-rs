//! The canvas's travels, none under Reduce Motion: a walk to the next or the previous photo, the one left stepping aside
//! the way the walk goes and fading as the one walked to comes in from the other side; and a photo opened from the
//! gallery flying from its tile to where the canvas lays it, its tile first cross-fading into its preview in place.

use super::view::Shown;
use crate::ds::motion::{self, Pace, Spring};
use crate::ds::theme;
use gpui::{Bounds, Pixels, Window, fill, point, size};
use std::time::{Duration, Instant};

/// A travel on a spring of `bounce` run whole within `pace`, from when it set off: how far it has gone, 0 to 1, a frame
/// asked for the next step; none once `pace` and its rest at its end have passed.
#[derive(Clone, Copy)]
pub struct Travel {
    spring: Spring,
    since: Instant,
    length: f64,
    rest: f64,
}

impl Travel {
    /// A travel setting off now, none under Reduce Motion.
    pub fn start(pace: Pace, bounce: f32) -> Option<Travel> {
        let pace = pace.get();
        (!pace.is_zero()).then(|| Travel { spring: Spring::of(pace.as_secs_f32(), bounce), since: motion::now(), length: pace.as_secs_f64(), rest: 0.0 })
    }

    /// The same travel setting off `by` later, standing at its start until then.
    pub fn after(self, by: Duration) -> Travel {
        Travel { since: self.since + by, ..self }
    }

    /// The same travel standing `by` at its end before it is over.
    pub fn resting(self, by: Duration) -> Travel {
        Travel { rest: by.as_secs_f64(), ..self }
    }

    pub fn gone(&self) -> Option<f64> {
        let t = motion::now().saturating_duration_since(self.since).as_secs_f64();
        if t < self.length {
            return Some(self.spring.value(t / self.length * self.spring.settled_after()));
        }
        (t < self.length + self.rest).then_some(1.0)
    }

    /// When it lands, the dissolve waiting on its arrival.
    pub fn arrives(&self) -> Instant {
        self.since + std::time::Duration::from_secs_f64(self.length)
    }
}

/// The photo left, where the canvas showed it, the way the walk goes (1 forward, −1 back) and its travel, set off as
/// what comes stands.
pub struct Walk {
    pub left: Shown,
    pub way: f64,
    travel: Travel,
}

impl Walk {
    /// A walk from `left` the way `way` goes setting off now, `Motion.walk` on a firm spring; none under Reduce Motion.
    pub fn start(left: Shown, way: f64) -> Option<Walk> {
        Travel::start(motion::WALK, 0.0).map(|travel| Walk { left, way, travel })
    }

    /// Its way and how far it has gone, a frame asked for the next step; none once it has settled.
    pub fn going(&self, window: &mut Window) -> Option<(f64, f64)> {
        let gone = self.travel.gone()?;
        window.request_animation_frame();
        Some((self.way, gone))
    }
}

/// The walk's step in drawable pixels on a screen of `backing` pixels a point, `Motion.walk-step`.
pub fn step(backing: f64) -> f64 {
    f64::from(theme::SPACE_LG) * backing
}

/// The photo left at `at`, faded `gone` of the way into the canvas's ground.
pub(super) fn paint_left(window: &mut Window, at: Bounds<Pixels>, left: &Shown, gone: f64) {
    left.buffer.paint(window, at);
    window.paint_quad(fill(at, theme::c(theme::CANVAS).opacity(gone as f32)));
}

/// A photo flying onto the canvas: the place in the window it took off from, its travel, `Motion.travel` on a spring
/// with a hair of give, and from a gallery tile when its cross-fade began, the tile standing over it until then.
#[derive(Clone, Copy)]
pub struct Flight {
    pub tile: Bounds<Pixels>,
    pub travel: Travel,
    pub crossing: Option<Instant>,
}

impl Flight {
    /// A flight setting off now from `at`, none under Reduce Motion.
    pub fn from(at: Bounds<Pixels>) -> Option<Flight> {
        Travel::start(motion::TRAVEL, 0.1).map(|travel| Flight { tile: at, travel, crossing: None })
    }

    /// A flight from the gallery's `tile`: the tile cross-fades into what flies, in its place, then it sets off.
    pub fn from_tile(tile: Bounds<Pixels>) -> Option<Flight> {
        let fade = motion::CROSS_FADE.get();
        Flight::from(tile).map(|f| Flight { travel: f.travel.after(fade), crossing: Some(motion::now()), ..f })
    }

    /// How much of the tile still shows over what flies at `now`: 1 as the flight begins, 0 once the cross-fade has run.
    pub fn tile_shown(&self, now: Instant) -> f32 {
        self.crossing.map_or(0.0, |since| 1.0 - share(since, now, motion::CROSS_FADE.get()))
    }

    /// Where a picture of `aspect` stands `gone` of the way from its tile, whole in it, to `to`, and what shows of it,
    /// from its tile to `room`, the canvas a zoomed view overflows.
    pub fn at(&self, aspect: f64, to: Bounds<Pixels>, room: Bounds<Pixels>, gone: f64) -> (Bounds<Pixels>, Bounds<Pixels>) {
        let cell = self.tile;
        let w = f64::from(cell.size.width).min(f64::from(cell.size.height) * aspect);
        let shape = size(gpui::px(w as f32), gpui::px((w / aspect) as f32));
        let whole = Bounds { origin: point(cell.center().x - shape.width / 2.0, cell.center().y - shape.height / 2.0), size: shape };
        (between(whole, to, gone), between(whole, room, gone))
    }
}

/// The share of `pace` run at `now` from `since`, 0 to 1; all of it for a pace stilled.
pub fn share(since: Instant, now: Instant, pace: Duration) -> f32 {
    if pace.is_zero() {
        return 1.0;
    }
    (now.saturating_duration_since(since).as_secs_f32() / pace.as_secs_f32()).min(1.0)
}

/// `gone` of the way from `a` to `b`.
fn between(a: Bounds<Pixels>, b: Bounds<Pixels>, gone: f64) -> Bounds<Pixels> {
    let mix = |p: Pixels, q: Pixels| p + (q - p) * gone as f32;
    Bounds { origin: point(mix(a.origin.x, b.origin.x), mix(a.origin.y, b.origin.y)), size: size(mix(a.size.width, b.size.width), mix(a.size.height, b.size.height)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::px;

    #[test]
    fn a_flight_leaves_its_tile_whole_and_lands_where_the_canvas_lays_the_photo() {
        let tile = Bounds { origin: point(px(100.0), px(200.0)), size: size(px(160.0), px(160.0)) };
        let to = Bounds { origin: point(px(300.0), px(80.0)), size: size(px(900.0), px(600.0)) };
        let room = Bounds { origin: point(px(280.0), px(60.0)), size: size(px(940.0), px(640.0)) };
        let flight = Flight { tile, travel: Travel { spring: Spring::of(0.42, 0.1), since: Instant::now(), length: 0.42, rest: 0.0 }, crossing: None };
        let (start, shown) = flight.at(1.5, to, room, 0.0);
        // A 3:2 picture whole in a square tile: its width the tile's, centred on its height.
        assert_eq!((start.origin.x, start.origin.y, start.size.width, start.size.height), (px(100.0), px(200.0) + px(80.0) - px(160.0 / 1.5 / 2.0), px(160.0), px(160.0 / 1.5)));
        assert_eq!(shown, start);
        assert_eq!(flight.at(1.5, to, room, 1.0), (to, room));
        // Twin: the tile's own square, stretched, is not where the picture leaves from.
        assert_ne!(start, tile);
    }

    /// A travel set off later stands at its start until then, and one resting at its end stands there before it is over.
    #[test]
    fn a_travel_waits_at_its_start_and_rests_at_its_end() {
        let travel = Travel { spring: Spring::of(0.42, 0.1), since: Instant::now(), length: 0.42, rest: 0.0 };
        assert_eq!(travel.after(Duration::from_secs(60)).gone(), Some(0.0), "set off a minute later, it still stands at its start");
        let over = Travel { since: Instant::now() - Duration::from_millis(500), ..travel };
        assert_eq!(over.resting(Duration::from_secs(60)).gone(), Some(1.0), "past its pace, it rests at its end");
        // Twin: without its rest the same travel is over.
        assert_eq!(over.gone(), None);
    }

    /// The tile shows whole as the flight begins and is gone once the cross-fade has run; twin: a flight from no tile
    /// shows none.
    #[test]
    fn a_flight_s_tile_fades_out_over_its_cross_fade() {
        let (t0, fade) = (Instant::now(), Duration::from_millis(150));
        assert_eq!((share(t0, t0, fade), share(t0, t0 + fade / 2, fade), share(t0, t0 + fade * 3, fade)), (0.0, 0.5, 1.0));
        assert_eq!(share(t0 + fade, t0, fade), 0.0, "nothing run before it begins");
        assert_eq!(share(t0, t0, Duration::ZERO), 1.0, "a pace stilled has run whole");
        let tile = Bounds { origin: point(px(0.0), px(0.0)), size: size(px(10.0), px(10.0)) };
        let travel = Travel { spring: Spring::of(0.42, 0.1), since: t0, length: 0.42, rest: 0.0 };
        let crossing = Flight { tile, travel, crossing: Some(t0) };
        assert!(crossing.tile_shown(t0) > 0.99 || motion::reduced());
        assert_eq!(Flight { crossing: None, ..crossing }.tile_shown(t0), 0.0);
    }

    #[test]
    fn a_walk_settles_without_passing_its_rest_and_a_flight_gives_a_hair() {
        let firm = Spring::of(0.2, 0.0);
        let walked: Vec<f64> = (0..=40).map(|i| firm.value(f64::from(i) / 40.0 * firm.settled_after())).collect();
        assert!(walked.windows(2).all(|w| w[1] >= w[0]) && walked.iter().all(|v| *v <= 1.0), "a firm walk never overshoots");
        // Twin: the flight's spring passes its rest on the way.
        let given = Spring::of(0.42, 0.1);
        assert!((0..=40).map(|i| given.value(f64::from(i) / 40.0 * given.settled_after())).any(|v| v > 1.0));
    }
}
