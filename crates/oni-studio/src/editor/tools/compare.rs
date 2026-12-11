//! Compare Before/After: the photo as a Reset lays it left of a split the hand moves, as it stands right of it; frames
//! together compare none, as the sheet stands in the canvas's place.

use crate::studio::Studio;
use gpui::{Context, Pixels, Point, Window};
use oni_settings::PipelineSettings;

/// How near the split a press grabs it, in points.
const GRAB: f64 = 8.0;

impl Studio {
    /// Compare on and off in the editor, the split at half the canvas.
    pub fn toggle_compare(&mut self, cx: &mut Context<Self>) {
        if self.editing && !self.together() {
            // Two states compared leave with it, the photo standing on the later.
            if self.editor.split.is_some() {
                self.editor.history.chosen.drain(..self.editor.history.chosen.len().saturating_sub(1));
            }
            self.lay_split(if self.editor.split.is_some() { None } else { Some(0.5) }, cx);
            self.offer();
        }
    }

    /// The split laid on the studio and on its canvas.
    pub fn lay_split(&mut self, split: Option<f32>, cx: &mut Context<Self>) {
        self.editor.split = split;
        self.canvas.update(cx, |c, cx| {
            c.split = split;
            cx.notify();
        });
        cx.notify();
    }

    /// The before while Compare is on: the photo as a Reset lays it, its White point the reading kept for it at rest.
    pub fn compared(&self, live: &PipelineSettings) -> Option<PipelineSettings> {
        self.editor.split?;
        if let Some(before) = self.versus(live) {
            return Some(before);
        }
        let before = oni_core::compare::reference(live);
        let white = oni_engine::measuring::white::kept(self.path(), &before);
        Some(oni_core::auto::rest_white(before, white))
    }

    /// Whether a press at `at` takes the split.
    pub fn grab_split(&self, at: Point<Pixels>, window: &Window) -> bool {
        let Some(split) = self.editor.split else { return false };
        let b = f64::from(window.scale_factor());
        let (x, _) = self.on_canvas(at, b);
        (x - f64::from(self.size.get().0.0) * f64::from(split)).abs() <= GRAB * b
    }

    /// The split under the hand, kept on the canvas.
    pub fn move_split(&mut self, at: Point<Pixels>, window: &Window, cx: &mut Context<Self>) {
        let (x, _) = self.on_canvas(at, f64::from(window.scale_factor()));
        let width = f64::from(self.size.get().0.0.max(1));
        self.lay_split(Some((x / width).clamp(0.0, 1.0) as f32), cx);
    }
}
