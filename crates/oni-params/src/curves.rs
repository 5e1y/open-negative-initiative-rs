//! The Colour tab's two drawn curves: a channel's tone curve, its points added, moved and removed by hand, and the
//! saturation by tone, five points over the output's light. Every move is one write of the photo's settings.

use oni_settings::PipelineSettings;
use oni_settings::cg::Point;
use oni_settings::curves::{Curve, CurveSet, SaturationCurve};
use oni_settings::levels::LevelsChannel;
use oni_settings::tone::Print;

/// The Curves block's tabs, in their order.
pub const CHANNELS: [LevelsChannel; 5] = [LevelsChannel::Linked, LevelsChannel::Luma, LevelsChannel::Red, LevelsChannel::Green, LevelsChannel::Blue];
/// Their names, English; the screen translates them.
pub const NAMES: [&str; 5] = [oni_i18n::marked("RGB"), oni_i18n::marked("Luma"), oni_i18n::marked("R"), oni_i18n::marked("G"), oni_i18n::marked("B")];
/// A press within this many points of a curve's point takes it, else adds one.
pub const REACH: f64 = 14.0;
/// A double click within this many points of a point's centre removes it.
pub const DOT: f64 = 4.0;
/// A press within this many points of a saturation point takes it, else the closest along the light.
pub const GRAB: f64 = 24.0;
/// How near in x the point a press added is found again among its neighbours.
const FOUND_WITHIN: f64 = 0.01;

/// A plot's size in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plot {
    pub w: f64,
    pub h: f64,
}

fn distance(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// The closest of `points` drawn within `reach` of `at`, the first of a tie.
fn nearest(points: &[Point], at: (f64, f64), reach: f64, screen: impl Fn(Point) -> (f64, f64)) -> Option<usize> {
    let near = points.iter().enumerate().map(|(i, p)| (i, distance(screen(*p), at))).filter(|(_, d)| *d < reach);
    near.fold(None, |best: Option<(usize, f64)>, (i, d)| if best.is_none_or(|(_, b)| d < b) { Some((i, d)) } else { best }).map(|(i, _)| i)
}

/// A curve's 0 to 1, y up, on the plot, y down.
pub fn screen(p: Point, plot: Plot) -> (f64, f64) {
    (p.x * plot.w, (1.0 - p.y) * plot.h)
}

pub fn normalized(at: (f64, f64), plot: Plot) -> Point {
    Point::new(at.0 / plot.w.max(1.0), 1.0 - at.1 / plot.h.max(1.0))
}

pub fn curve(s: &PipelineSettings, tab: usize) -> &Curve {
    s.manual_curves.get(CHANNELS[tab.min(4)])
}

/// A press on tab `tab`'s plot: the point within reach goes to the pointer, else one is added there; the settings and
/// the point the drag goes on moving.
pub fn pressed(s: &PipelineSettings, tab: usize, at: (f64, f64), plot: Plot) -> (PipelineSettings, Option<usize>) {
    let mut next = s.clone();
    let c = next.manual_curves.get_mut(CHANNELS[tab.min(4)]);
    if let Some(n) = nearest(&c.points, at, REACH, |p| screen(p, plot)) {
        c.move_point(n, normalized(at, plot));
        return (next, Some(n));
    }
    let added = normalized(at, plot);
    c.add(added);
    let found = c.points.iter().position(|p| (p.x - added.x).abs() < FOUND_WITHIN);
    (next, found)
}

/// The held point at the pointer, held by its neighbours.
pub fn dragged(s: &PipelineSettings, tab: usize, index: usize, at: (f64, f64), plot: Plot) -> PipelineSettings {
    let mut next = s.clone();
    next.manual_curves.get_mut(CHANNELS[tab.min(4)]).move_point(index, normalized(at, plot));
    next
}

/// A double click on an inner point removes it, the last drawn first; none where no point lies under the pointer.
pub fn removed(s: &PipelineSettings, tab: usize, at: (f64, f64), plot: Plot) -> Option<PipelineSettings> {
    let c = curve(s, tab);
    let index = c.points.iter().rposition(|p| distance(screen(*p, plot), at) <= DOT)?;
    let mut next = s.clone();
    next.manual_curves.get_mut(CHANNELS[tab.min(4)]).remove(index);
    (next != *s).then_some(next)
}

/// The tabs whose curve leaves the diagonal.
pub fn marked(s: &PipelineSettings) -> [bool; 5] {
    CHANNELS.map(|c| !s.manual_curves.get(c).is_neutral())
}

pub fn rest(s: &PipelineSettings) -> PipelineSettings {
    PipelineSettings { manual_curves: CurveSet::default(), ..s.clone() }
}

/// The curve drawn on the plot in `steps` segments.
pub fn trace(s: &PipelineSettings, tab: usize, plot: Plot, steps: usize) -> Vec<(f64, f64)> {
    let evaluated = curve(s, tab).evaluated();
    (0..=steps).map(|i| i as f64 / steps as f64).map(|x| screen(Point::new(x, evaluated.value(x)), plot)).collect()
}

/// The saturation reads perceived light; the plot lays it on linear light, as the histogram under it is.
const GAMMA: f64 = Print::DISPLAY_GAMMA as f64;

pub fn saturation_screen(p: Point, plot: Plot) -> (f64, f64) {
    (p.x.powf(GAMMA) * plot.w, (1.0 - p.y) * plot.h)
}

fn saturation_asked(at: (f64, f64), plot: Plot) -> Point {
    let across = (at.0 / plot.w.max(1.0)).clamp(0.0, 1.0);
    Point::new(across.powf(1.0 / GAMMA), 1.0 - at.1 / plot.h.max(1.0))
}

/// A press on the saturation's plot takes the point within grab, else the closest along the light, and lays it at
/// the pointer at once.
pub fn saturation_pressed(s: &PipelineSettings, at: (f64, f64), plot: Plot) -> (PipelineSettings, usize) {
    let points = &s.saturation.points;
    let along = |p: &Point| (saturation_screen(*p, plot).0 - at.0).abs();
    let closest = (0..points.len()).min_by(|a, b| along(&points[*a]).total_cmp(&along(&points[*b]))).unwrap_or(0);
    let index = nearest(points, at, GRAB, |p| saturation_screen(p, plot)).unwrap_or(closest);
    (saturation_dragged(s, index, at, plot), index)
}

pub fn saturation_dragged(s: &PipelineSettings, index: usize, at: (f64, f64), plot: Plot) -> PipelineSettings {
    let mut next = s.clone();
    next.saturation.move_point(index, saturation_asked(at, plot));
    next
}

/// A double click: the points as they stood before its first press, the one under it neutral on its tone.
pub fn saturation_rested(s: &PipelineSettings, before: &SaturationCurve, at: (f64, f64), plot: Plot) -> Option<PipelineSettings> {
    let index = nearest(&before.points, at, GRAB, |p| saturation_screen(p, plot)).or_else(|| nearest(&s.saturation.points, at, GRAB, |p| saturation_screen(p, plot)))?;
    let mut next = PipelineSettings { saturation: before.clone(), ..s.clone() };
    let x = next.saturation.points[index].x;
    next.saturation.move_point(index, Point::new(x, 0.5));
    Some(next)
}

pub fn saturation_rest(s: &PipelineSettings) -> PipelineSettings {
    PipelineSettings { saturation: SaturationCurve::default(), ..s.clone() }
}

pub fn saturation_trace(s: &PipelineSettings, plot: Plot, steps: usize) -> Vec<(f64, f64)> {
    let evaluated = Curve { points: s.saturation.points.clone() }.evaluated();
    (0..=steps).map(|i| i as f64 / steps as f64).map(|x| saturation_screen(Point::new(x, evaluated.value(x).clamp(0.0, 1.0)), plot)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIDE: Plot = Plot { w: 300.0, h: 300.0 };
    const BAND: Plot = Plot { w: 308.0, h: 96.0 };

    #[test]
    fn a_press_near_a_point_takes_it_and_elsewhere_adds_one_the_drag_moves() {
        let s = PipelineSettings::default();
        let (next, index) = pressed(&s, 0, (6.0, 292.0), SIDE);
        assert_eq!((next.manual_curves.linked.points.len(), index), (2, Some(0)));
        let (next, index) = pressed(&s, 3, (150.0, 90.0), SIDE);
        assert_eq!((next.manual_curves.green.points.len(), index), (3, Some(1)));
        let moved = dragged(&next, 3, 1, (165.0, 60.0), SIDE);
        assert_eq!(moved.manual_curves.green.points[1], Point::new(0.55, 0.8));
        assert_eq!(marked(&moved), [false, false, false, true, false]);
        // Twin: a press just past the reach adds a point instead of taking the end.
        assert_eq!(pressed(&s, 0, (14.0, 300.0), SIDE).0.manual_curves.linked.points.len(), 3);
    }

    #[test]
    fn a_double_click_removes_an_inner_point_never_an_end() {
        let s = pressed(&PipelineSettings::default(), 2, (150.0, 150.0), SIDE).0;
        assert_eq!(removed(&s, 2, (151.0, 149.0), SIDE).map(|n| n.manual_curves.red.points.len()), Some(2));
        assert!(removed(&s, 2, (0.0, 300.0), SIDE).is_none(), "an end stays");
        // Twin: a double click off every point removes none.
        assert!(removed(&s, 2, (150.0, 140.0), SIDE).is_none());
    }

    #[test]
    fn a_saturation_press_takes_the_point_under_it_else_the_closest_along_the_light() {
        let s = PipelineSettings::default();
        let middle = saturation_screen(s.saturation.points[2], BAND);
        let (next, index) = saturation_pressed(&s, (middle.0 + 3.0, 20.0), BAND);
        assert_eq!(index, 2);
        assert!(next.saturation.points[2].y > 0.7, "the point rises to the pointer at once");
        let (_, index) = saturation_pressed(&s, (BAND.w - 2.0, 90.0), BAND);
        assert_eq!(index, 4);
        // Twin: a press by the black end never takes the white one.
        assert_ne!(saturation_pressed(&s, (1.0, 90.0), BAND).1, 4);
    }

    #[test]
    fn a_saturation_double_click_lays_the_point_neutral_from_before_its_first_press() {
        let s = PipelineSettings::default();
        let at = saturation_screen(s.saturation.points[1], BAND);
        let (pressed_once, _) = saturation_pressed(&s, (at.0, 10.0), BAND);
        let rested = saturation_rested(&pressed_once, &s.saturation, (at.0, 10.0), BAND).expect("a point under it");
        assert_eq!(rested.saturation, s.saturation);
        // Twin: the press alone left it raised.
        assert_ne!(pressed_once.saturation, s.saturation);
    }
}
