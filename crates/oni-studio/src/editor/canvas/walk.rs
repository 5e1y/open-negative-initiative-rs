//! The canvas's travels, none under Reduce Motion: a walk to the next or the previous photo, the one left stepping aside
//! the way the walk goes and fading as the one walked to comes in from the other side; and a photo opened from the
//! gallery flying from its tile to where the canvas lays it.

use super::view::Shown;
use crate::ds::motion::{self, Pace, Spring};
use crate::ds::theme;
use gpui::{Bounds, Pixels, Window, fill, point, size};
use std::time::Instant;

/// A travel on a spring of `bounce` run whole within `pace`, from when it set off: how far it has gone, 0 to 1, a frame
/// asked for the next step; none once `pace` has passed.
#[derive(Clone, Copy)]
pub struct Travel {
    spring: Spring,
    since: Instant,
    length: f64,
}

impl Travel {
    /// A travel setting off now, none under Reduce Motion.
    pub fn start(pace: Pace, bounce: f32) -> Option<Travel> {
        let pace = pace.get();
        (!pace.is_zero()).then(|| Travel { spring: Spring::of(pace.as_secs_f32(), bounce), since: motion::now(), length: pace.as_secs_f64() })
    }

    pub fn gone(&self) -> Option<f64> {
        let t = motion::now().saturating_duration_since(self.since).as_secs_f64();
        (t < self.length).then(|| self.spring.value(t / self.length * self.spring.settled_after()))
    }

    /// When it lands, the dissolve waiting on its arrival.
    pub fn arrives(&self) -> Instant {
        self.since + std::time::Duration::from_secs_f64(self.length)
    }
}

/// The photo left, where the canvas showed it, the way the walk goes (1 forward, −1 back) and its travel, set off once
/// what comes is ready.
pub struct Walk {
    pub left: Shown,
    pub way: f64,
    travel: Option<Travel>,
}

impl Walk {
    /// A walk from `left` the way `way` goes, waiting on what comes; none under Reduce Motion.
    pub fn pending(left: Shown, way: f64) -> Option<Walk> {
        (!motion::WALK.get().is_zero()).then_some(Walk { left, way, travel: None })
    }

    /// What comes is ready: the walk sets off, `Motion.walk` on a firm spring.
    pub fn ready(&mut self) {
        if self.travel.is_none() {
            self.travel = Travel::start(motion::WALK, 0.0);
        }
    }

    /// Its way and how far it has gone, a frame asked for the next step; none while it waits or once it has settled.
    pub fn going(&self, window: &mut Window) -> Option<(f64, f64)> {
        let gone = self.travel?.gone()?;
        window.request_animation_frame();
        Some((self.way, gone))
    }

    /// It has set off and settled.
    pub fn over(&self) -> bool {
        self.travel.is_some_and(|t| t.gone().is_none())
    }
}

/// The walk's step in drawable pixels on a screen of `backing` pixels a point, `Motion.walk-step`.
pub fn step(backing: f64) -> f64 {
    f64::from(theme::SPACE_LG) * backing
}

/// The photo left at `at`, faded `gone` of the way into the canvas's ground.
pub(super) fn paint_left(window: &mut Window, at: Bounds<Pixels>, left: &Shown, gone: f64) {
    window.paint_surface(at, left.buffer.0.clone());
    window.paint_quad(fill(at, theme::c(theme::CANVAS).opacity(gone as f32)));
}

/// A photo opened from the gallery: its tile's place in the window as it took off, and its travel, `Motion.travel` on
/// a spring with a hair of give.
#[derive(Clone, Copy)]
pub struct Flight {
    pub tile: Bounds<Pixels>,
    pub travel: Travel,
}

impl Flight {
    pub fn from(tile: Bounds<Pixels>) -> Option<Flight> {
        Travel::start(motion::TRAVEL, 0.1).map(|travel| Flight { tile, travel })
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
        let flight = Flight { tile, travel: Travel { spring: Spring::of(0.42, 0.1), since: Instant::now(), length: 0.42 } };
        let (start, shown) = flight.at(1.5, to, room, 0.0);
        // A 3:2 picture whole in a square tile: its width the tile's, centred on its height.
        assert_eq!((start.origin.x, start.origin.y, start.size.width, start.size.height), (px(100.0), px(200.0) + px(80.0) - px(160.0 / 1.5 / 2.0), px(160.0), px(160.0 / 1.5)));
        assert_eq!(shown, start);
        assert_eq!(flight.at(1.5, to, room, 1.0), (to, room));
        // Twin: the tile's own square, stretched, is not where the picture leaves from.
        assert_ne!(start, tile);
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
