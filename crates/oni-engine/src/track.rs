//! A slider's arithmetic: what a drag asks for, finer under Option, and what a scroll travels.

use std::time::Duration;

/// Travel per point while Option is held.
pub const FINE: f32 = 0.2;
/// Points of travel per point of trackpad glide.
pub const TRACKPAD_TRAVEL: f32 = 0.25;
/// Points of travel per line of a wheel.
pub const WHEEL_LINE: f32 = 10.0;
/// Neither device reports a real end, so this long without an event ends a scroll.
pub const SCROLL_IDLE: Duration = Duration::from_millis(160);

/// A touch surface's points damped, a wheel's lines spread.
pub fn scroll_travel(along: f32, precise: bool) -> f32 {
    along * if precise { TRACKPAD_TRAVEL } else { WHEEL_LINE }
}

/// How a track lays its range under the hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bend {
    Even,
    /// Piecewise even either side of this value, which stands at the middle of the travel.
    Centre(f32),
}

/// `DSTrack.asked`, unclamped: the start plus the translation over the span, finer under Option.
pub fn asked(start: f32, translation: f32, span: f32, fine: bool) -> f32 {
    if span <= 0.0 {
        return start;
    }
    start + translation / span * if fine { FINE } else { 1.0 }
}

pub fn clamped(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_is_relative_and_option_slows_it() {
        assert_eq!(asked(0.5, 100.0, 200.0, false), 1.0);
        assert!((asked(0.5, 100.0, 200.0, true) - 0.6).abs() < 1e-6);
        assert_eq!(clamped(asked(0.9, 100.0, 200.0, false)), 1.0);
        // Twin: an absolute drag would land on the pointer, not on start plus travel.
        assert_ne!(asked(0.2, 10.0, 200.0, false), 10.0 / 200.0);
    }

}

#[cfg(test)]
mod scroll_tests {
    use super::*;

    #[test]
    fn a_wheel_line_travels_ten_points_and_a_trackpad_point_a_quarter() {
        assert_eq!(scroll_travel(1.0, false), 10.0);
        assert_eq!(scroll_travel(-2.0, false), -20.0);
        assert_eq!(scroll_travel(8.0, true), 2.0);
        assert_ne!(scroll_travel(1.0, false), scroll_travel(1.0, true), "twin: the two devices part");
        assert_eq!(SCROLL_IDLE.as_secs_f64(), 0.16);
    }

    /// The drag follows the pointer point for point, the scroll a quarter of
    /// it, and a wheel notch is 2 to 5 % of a block's track, `panelWidth - 2 × Space.md`.
    #[test]
    fn the_drag_is_not_damped_and_a_notch_is_a_few_percent_of_the_track() {
        let (glide, width) = (100.0, 260.0);
        let dragged = asked(0.0, glide, width, false);
        let scrolled = asked(0.0, scroll_travel(glide, true), width, false);
        assert!((dragged / scrolled - 1.0 / TRACKPAD_TRAVEL).abs() < 1e-4);
        assert!((asked(0.0, width, width, false) - 1.0).abs() < 1e-6, "a track's width crosses it whole");
        let usable = 320.0 - 2.0 * 16.0;
        let per_notch = scroll_travel(1.0, false) / usable;
        assert!(per_notch > 0.02 && per_notch < 0.05, "{per_notch}");
        // Twin: a wheel damped like the trackpad would move under 1 % a notch.
        assert!(scroll_travel(1.0, false) * TRACKPAD_TRAVEL / usable < 0.02);
        assert!(FINE < 1.0 && TRACKPAD_TRAVEL * FINE < TRACKPAD_TRAVEL, "⌥ is finer still");
    }
}
