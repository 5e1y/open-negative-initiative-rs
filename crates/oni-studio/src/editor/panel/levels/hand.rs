//! The hand on the levels' track: a press catching a handle where it stands, a drag moving it from there, ⌥ finer, a
//! scroll along the track, and a script's hand; every move is one step of each knob it moved, so frames shown together
//! move by the same distance from their own windows.

use super::{GRAB, TRACK, width};
use crate::ds::geom;
use crate::editor::panel::track;
use crate::studio::Studio;
use gpui::{Context, MouseDownEvent, ScrollDelta, ScrollEvent};
use oni_params::levels::{self, CHANNELS, Grip};
use oni_settings::PipelineSettings;

/// The handle a hand holds: its place on the track as it was taken, the pointer's x in the window then, and whether ⌥
/// asked the finest move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held {
    pub grip: Grip,
    start: f32,
    from: f32,
    fine: bool,
}

impl Held {
    /// Where the handle is asked to stand with the pointer at `x`: from its place by the pointer's travel, never under it.
    fn asked(&self, x: f32) -> f32 {
        track::clamped(track::asked(self.start, x - self.from, width(), self.fine))
    }
}

impl Studio {
    /// A press on the track catches the handle under it, the front one first, where it stands; a double click lays its
    /// rest alone.
    pub(super) fn levels_press(&mut self, e: &MouseDownEvent, cx: &mut Context<Self>) {
        let Some(b) = geom::get(&format!("track:{TRACK}")) else { return };
        let (s, channel) = (self.settings(), self.levels_channel());
        let at = f32::from(e.position.x - b.origin.x) / width();
        let Some(grip) = levels::caught(s, channel, at, GRAB / width()) else { return };
        if e.click_count >= 2 {
            return self.command(levels::rested(s, channel, grip), cx);
        }
        let held = Held { grip, start: levels::place(s, channel, grip), from: f32::from(e.position.x), fine: e.modifiers.alt };
        self.store.hold();
        (self.editor.panel.levels.held, self.editor.panel.drag) = (Some(held), Some(TRACK));
        cx.notify();
    }

    /// The pointer held on a handle moved to `x` in the window.
    pub fn levels_slide(&mut self, x: f32, cx: &mut Context<Self>) {
        let Some(held) = self.editor.panel.levels.held else { return };
        let next = levels::moved(self.settings(), self.levels_channel(), held.grip, held.asked(x));
        self.levels_lay(&next, cx);
    }

    /// The hand off the track, whether it held a handle: its moves one step of the history.
    pub fn levels_release(&mut self) -> bool {
        let held = self.editor.panel.levels.held.take().is_some();
        if held {
            self.store.release();
        }
        held
    }

    /// A scroll along the track moves the handle under the pointer, else the nearest, a trackpad's points a quarter each
    /// and a wheel's lines ten points, ⌥ a fifth as far; a scroll across it is the panel's.
    pub(super) fn levels_scroll(&mut self, e: &ScrollEvent, cx: &mut Context<Self>) {
        let (dx, dy, precise) = match e.delta {
            ScrollDelta::Pixels(p) => (f32::from(p.x), f32::from(p.y), true),
            ScrollDelta::Lines(l) => (l.x, l.y, false),
        };
        let Some(b) = geom::get(&format!("track:{TRACK}")) else { return };
        if dx == 0.0 || dx.abs() <= dy.abs() || self.editor.panel.levels.held.is_some() {
            return;
        }
        cx.stop_propagation();
        let (s, channel) = (self.settings(), self.levels_channel());
        let grip = levels::scrolled(s, channel, f32::from(e.position.x - b.origin.x) / width(), GRAB / width());
        let at = track::clamped(track::asked(levels::place(s, channel, grip), track::scroll_travel(dx, precise), width(), e.modifiers.alt));
        let next = levels::moved(s, channel, grip, at);
        self.scroll_held(cx);
        self.levels_lay(&next, cx);
    }

    /// A script's hand: `grip` of channel `tab` laid at `at` of the track, or at its rest where `at` is none.
    pub fn levels_step(&mut self, tab: usize, grip: &str, at: Option<f32>, cx: &mut Context<Self>) {
        let Some(grip) = Grip::ALL.into_iter().find(|g| g.name().eq_ignore_ascii_case(grip)) else { return };
        self.levels_tab(tab.min(2), cx);
        let (s, channel) = (self.settings(), CHANNELS[tab.min(2)]);
        match at {
            Some(at) => self.levels_lay(&levels::moved(s, channel, grip, at), cx),
            None => self.command(levels::rested(s, channel, grip), cx),
        }
    }

    /// `next` laid as one step of each handle it moves off the open photo.
    fn levels_lay(&mut self, next: &PipelineSettings, cx: &mut Context<Self>) {
        for step in levels::steps(self.settings(), next) {
            self.command(step, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A press anywhere on a handle takes it where it stands; the pointer's travel moves it, a fifth as far under ⌥.
    #[test]
    fn a_handle_moves_by_the_pointer_s_travel_never_to_the_pointer() {
        let held = Held { grip: Grip::White, start: 0.6, from: 300.0, fine: false };
        assert_eq!(held.asked(300.0), 0.6, "a press released in place leaves the handle where it stood");
        assert!((held.asked(300.0 + width() / 10.0) - 0.7).abs() < 1e-5);
        let fine = Held { fine: true, ..held };
        assert!((fine.asked(300.0 + width() / 10.0) - 0.62).abs() < 1e-5);
        assert_eq!(held.asked(300.0 + 2.0 * width()), 1.0, "held to the track's end");
        // Twin: the pointer's own place on a track starting at 0 would have laid it elsewhere.
        assert!((300.0 / width() - held.asked(300.0)).abs() > 0.01);
    }
}
