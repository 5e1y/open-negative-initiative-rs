//! Copy Crop, Paste Crop and Paste Crop to Roll, atop the Crop tab as the app's: the framing whole (frame, ratio, angle,
//! turns, mirrors and measuring window) carried, the open photo's fitted inside its own scan.

use crate::prepare_flat::segment;
use crate::studio::Studio;
use crate::theme;
use gpui::{Context, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div, prelude::FluentBuilder, px};
use oni_i18n::{tr, trn};

impl Studio {
    pub fn crop_board(&self, cx: &Context<Self>) -> impl IntoElement {
        let can = self.store.has_copied_framing();
        let key = |id: &'static str, label: String, on: bool| segment(id.into(), label, false).flex_1().relative().child(crate::geom::probe(id)).when(!on, |k| k.opacity(0.4));
        let copy = key("copy-crop", tr("Copy Crop").to_string(), true).on_click(cx.listener(|this, _e, _w, cx| {
            this.store.copy_framing();
            cx.notify();
        }));
        let paste = key("paste-crop", tr("Paste Crop").to_string(), can).when(can, |k| k.on_click(cx.listener(|this, _e, _w, cx| this.paste_framing(false, cx))));
        let roll = key("paste-crop-roll", tr("Paste Crop to Roll").to_string(), can).when(can, |k| k.on_click(cx.listener(|this, _e, _w, cx| this.paste_framing(true, cx))));
        let row = div().flex().gap(px(theme::SPACE_XS)).child(copy).child(paste);
        div().flex().flex_col().gap(px(theme::SPACE_XS)).px(px(theme::SPACE_MD)).pt(px(theme::SPACE_SM)).child(row).child(roll)
    }

    /// The copied crop on the open photo or the gallery's selection, or on every photo prepared with the open one's
    /// roll, one step; each photo it reached drawn again.
    pub fn paste_framing(&mut self, roll: bool, cx: &mut Context<Self>) {
        let mut targets = self.targets();
        if roll {
            let Some(open) = targets.first().cloned().filter(|_| self.editing) else { return };
            let members = self.store.roll_key().map(|k| self.store.measured_with(k)).unwrap_or_default();
            targets.extend(members.into_iter().filter(|m| *m != open));
        }
        let size = self.scan(cx).filter(|_| self.editing);
        let rewritten = self.store.paste_framing(&targets, size);
        if roll && rewritten > 0 {
            self.notice = Some(trn("Crop pasted on one photo.", "Crop pasted on {n} photos of the roll.", rewritten as u64).to_string());
        }
        self.pasted(cx);
        if !self.editing {
            targets.iter().for_each(|t| self.drawer.ask_first(t));
        }
    }
}
