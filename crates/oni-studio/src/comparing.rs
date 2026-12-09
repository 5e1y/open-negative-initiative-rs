//! Compare Before/After: the photo as a Reset lays it left of a split the hand moves, as it stands right of it.

use crate::studio::Studio;
use gpui::{Context, Pixels, Point, Window};
use oni_settings::PipelineSettings;

/// How near the split a press grabs it, in points.
const GRAB: f64 = 8.0;

impl Studio {
    /// Compare on and off in the editor, the split at half the canvas.
    pub fn toggle_compare(&mut self, cx: &mut Context<Self>) {
        if self.editing {
            // Two states compared leave with it, the photo standing on the later.
            if self.split.is_some() {
                self.chosen.drain(..self.chosen.len().saturating_sub(1));
            }
            self.lay_split(if self.split.is_some() { None } else { Some(0.5) }, cx);
            self.offer();
        }
    }

    /// The split laid on the studio and on its canvas.
    pub fn lay_split(&mut self, split: Option<f32>, cx: &mut Context<Self>) {
        self.split = split;
        self.canvas.update(cx, |c, cx| {
            c.split = split;
            cx.notify();
        });
        cx.notify();
    }

    /// The before while Compare is on: the photo as a Reset lays it, its White point the reading kept for it at rest.
    pub fn compared(&self, live: &PipelineSettings) -> Option<PipelineSettings> {
        self.split?;
        if let Some(before) = self.versus(live) {
            return Some(before);
        }
        let before = oni_core::compare::reference(live);
        let white = oni_engine::measuring::white::kept(self.path(), &before);
        Some(oni_core::auto::rest_white(before, white))
    }

    /// A press near the split holds it.
    pub fn grab_split(&mut self, at: Point<Pixels>, window: &Window) -> bool {
        let Some(split) = self.split else { return false };
        let b = f64::from(window.scale_factor());
        let (x, _) = self.on_canvas(at, b);
        self.splitting = (x - f64::from(self.size.get().0.0) * f64::from(split)).abs() <= GRAB * b;
        self.splitting
    }

    /// The split under the hand, kept on the canvas.
    pub fn move_split(&mut self, at: Point<Pixels>, window: &Window, cx: &mut Context<Self>) {
        let (x, _) = self.on_canvas(at, f64::from(window.scale_factor()));
        let width = f64::from(self.size.get().0.0.max(1));
        self.lay_split(Some((x / width).clamp(0.0, 1.0) as f32), cx);
    }
}
