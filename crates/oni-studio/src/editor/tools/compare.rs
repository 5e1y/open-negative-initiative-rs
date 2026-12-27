//! Compare Before/After: the photo as a Reset lays it left of a split the hand moves, as it stands right of it; frames
//! together compare on their sheet, each frame's before laid where it lies.

use crate::ds::geom::probe;
use crate::ds::keycap;
use crate::ds::theme::{self, c, px};
use crate::editor::navigate::Hold;
use crate::studio::Studio;
use gpui::{AnyElement, Context, CursorStyle, FontWeight, Pixels, Point, Window, div, prelude::*};
use oni_settings::PipelineSettings;

impl Studio {
    /// Compare on and off in the editor, the split at half the canvas.
    pub fn toggle_compare(&mut self, cx: &mut Context<Self>) {
        if self.editing {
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

    /// The before while Compare is on of the photo at `path` showing `live`, one rule for every photo open: the state
    /// a key chose, else the photo as a Reset lays it, its White point the reading kept for it at rest.
    pub fn compared(&self, path: &str, live: &PipelineSettings) -> Option<PipelineSettings> {
        self.editor.split?;
        if let Some(before) = self.versus(path, live) {
            return Some(before);
        }
        let before = oni_core::compare::reference(live);
        let white = oni_engine::measuring::white::kept(path, &before);
        Some(oni_core::compare::beside(oni_core::auto::rest_white(before, white), live))
    }

    /// Whether a press at `at` takes the split.
    pub fn grab_split(&self, at: Point<Pixels>, window: &Window) -> bool {
        let Some(split) = self.editor.split else { return false };
        let b = f64::from(window.scale_factor());
        let (x, _) = self.on_canvas(at, b);
        (x - f64::from(self.size.get().0.0) * f64::from(split)).abs() <= f64::from(theme::SPLIT_GRAB) / 2.0 * b
    }

    /// The split under the hand, kept on the canvas.
    pub fn move_split(&mut self, at: Point<Pixels>, window: &Window, cx: &mut Context<Self>) {
        let (x, _) = self.on_canvas(at, f64::from(window.scale_factor()));
        let width = f64::from(self.size.get().0.0.max(1));
        self.lay_split(Some((x / width).clamp(0.0, 1.0) as f32), cx);
    }

    /// The split's guide over the canvas: its line on a dark edge, thicker and lit under the hand or held, the knob across
    /// its middle growing with it, and each side's name near its top; the band around it shows it moves sideways.
    pub fn split_guide(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let split = self.editor.split?;
        let ((w, h), scale) = self.canvas.read(cx).size.get();
        let (width, height) = (w as f32 / scale.max(1.0), h as f32 / scale.max(1.0));
        let x = (width * split).round();
        let held = matches!(self.editor.hold, Some(Hold::Split)) || keycap::touch("split", true).over;
        let (thick, ink) = if held { (2.0 * theme::GUIDE_LINE, theme::WHITE) } else { (theme::GUIDE_LINE, theme::GUIDE) };
        let laid = |breadth: f32| div().absolute().top_0().h_full().left(px(((theme::SPLIT_GRAB - breadth) / 2.0).floor())).w(px(breadth));
        let edge = laid(thick + 2.0 * theme::GUIDE_LINE).bg(c(theme::CONTRAST_EDGE));
        let (before, after) = self.split_names();
        let name = |text: String, shift: f32| {
            let at = div().absolute().top(px(theme::SPACE_SM)).left(px(theme::SPLIT_GRAB / 2.0 + shift)).w(px(0.0)).flex().justify_center();
            let text = div().whitespace_nowrap().text_size(px(theme::CAPTION_SIZE)).line_height(px(theme::CAPTION_LINE)).child(text);
            at.child(text.font_weight(FontWeight::NORMAL).text_color(c(theme::TEXT)))
        };
        let knob = div().absolute().left(px(theme::SPLIT_GRAB / 2.0)).top(px(((height - theme::SLIDER_HEIGHT) / 2.0).round()));
        let band = div().id("split").absolute().top_0().h_full().left(px(x - theme::SPLIT_GRAB / 2.0)).w(px(theme::SPLIT_GRAB));
        let band = band.cursor(CursorStyle::ResizeLeftRight).child(keycap::sense("split".into(), false)).child(probe("split")).child(edge);
        let band = band.child(laid(thick).bg(c(ink)).child(probe("split-line")));
        let band = band.child(knob.child(crate::ds::rail::handle("split", c(theme::KEYCAP), held)));
        Some(band.child(name(before, -theme::SPLIT_LABEL_INSET)).child(name(after, theme::SPLIT_LABEL_INSET)).into_any_element())
    }
}
