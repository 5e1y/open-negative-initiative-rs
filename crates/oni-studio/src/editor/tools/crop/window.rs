//! The measuring window, Crop's last block: Set Window arms its frame on the photo, proposing one inside the crop where
//! none is placed; untouched it follows the crop, which never moves it, and its Reset lets it follow again.

use crate::ds::{self, Told};
use crate::ds::theme::{self, px};
use crate::studio::Studio;
use gpui::{AnyElement, Context, div, prelude::*};
use oni_core::Command;
use oni_i18n::tr;

impl Studio {
    /// The block: what the window is for, Set Window (Apply Window while armed), Copy and Paste Window.
    pub fn window_block(&self, cx: &Context<Self>) -> AnyElement {
        let armed = self.editor.crop.window;
        let tip = tr(
            "Shows a frame on the photo; the balance keys and the histogram read only what it holds. Untouched, it follows the crop; the crop never moves it.",
        );
        let set = ds::flat("window-set", None, if armed { tr("Apply Window") } else { tr("Set Window") }, armed, true).child(ds::lamp(armed)).told(tip);
        let set = set.on_click(cx.listener(|this, _e, _w, cx| this.toggle_window(cx)));
        let placed = self.settings().geometry.measure_window.is_some();
        let reset = placed.then(|| {
            let key = ds::mini("reset-Measuring Window", None, Some(tr("Reset").into()), true);
            key.on_click(cx.listener(|this, _e, _w, cx| {
                cx.stop_propagation();
                this.lay_window(None, cx);
            }))
            .into_any_element()
        });
        let note = ds::note(tr("Acts on this photo alone: the balance keys and the histogram read only what it frames."), false);
        let body = div().flex().flex_col().gap(px(theme::SPACE_SM)).child(note).child(set).child(self.window_pair(placed, cx));
        self.own_block(oni_i18n::marked("Measuring Window"), "crop", reset, body, cx)
    }

    /// Set Window: the window's frame on the photo, one placed inside the crop where none is; pressed again, the crop's.
    pub fn toggle_window(&mut self, cx: &mut Context<Self>) {
        if !self.editor.crop.window {
            let mut g = self.settings().geometry;
            g.propose_measure_window(self.settings().sheet.is_some());
            self.lay_window(g.measure_window, cx);
        }
        self.editor.crop.window = !self.editor.crop.window;
        cx.notify();
    }

    /// The window laid on the open photo, one step; none lets it follow the crop.
    fn lay_window(&mut self, window: Option<oni_settings::cg::Rect>, cx: &mut Context<Self>) {
        let mut next = self.settings().clone();
        next.geometry.measure_window = window;
        if next != *self.settings() {
            self.command(Command::Write(Box::new(next)), cx);
        }
    }

    /// Copy Window and Paste Window, the window alone carried from one photo to another.
    fn window_pair(&self, placed: bool, cx: &Context<Self>) -> impl IntoElement {
        let can = self.editor.crop.copied_window.is_some();
        let copy = ds::flat("copy-window", None, tr("Copy Window"), false, placed).flex_1().told(tr("Copy Measuring Window")).when(placed, |k| {
            k.on_click(cx.listener(|this, _e, _w, cx| {
                this.editor.crop.copied_window = this.settings().geometry.measure_window;
                cx.notify();
            }))
        });
        let paste = ds::flat("paste-window", None, tr("Paste Window"), false, can).flex_1().told(tr("Paste Measuring Window"));
        let paste = paste.when(can, |k| k.on_click(cx.listener(|this, _e, _w, cx| this.lay_window(this.editor.crop.copied_window, cx))));
        div().flex().gap(px(theme::SPACE_SM)).child(copy).child(paste)
    }
}
