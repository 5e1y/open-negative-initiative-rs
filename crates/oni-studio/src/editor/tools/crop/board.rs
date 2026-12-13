//! Copy Crop, Paste Crop and Paste Crop to Roll, atop the Crop pane: the framing whole (frame, ratio, angle, turns,
//! mirrors and measuring window) carried, the open photo's fitted inside its own scan; and the size the crop keeps.

use crate::ds::geom::probe;
use crate::ds::{self, Told};
use crate::ds::theme::c;
use crate::studio::Studio;
use crate::ds::theme;
use gpui::{Context, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div, prelude::FluentBuilder};
use crate::ds::theme::px;
use oni_i18n::{tr, trn};
use oni_settings::frame::Geometry;

impl Studio {
    pub fn crop_board(&self, cx: &Context<Self>) -> impl IntoElement {
        let can = self.store.has_copied_framing();
        let kept = self.kept_size(cx).map_or_else(String::new, |(w, h)| format!("{w:.0} × {h:.0} px"));
        let kept = ds::readout(kept).child(probe("crop-kept"));
        let g = self.settings().geometry;
        let modified = Geometry::reset_keeping(&g) != g;
        // Laid at rest too, hidden and out of reach, so the glass beside it never moves and the keyboard never lands on it.
        let reset = ds::mini("crop-reset", None, Some(tr("Reset").into()), modified)
            .told(tr("Puts the crop at rest: the whole photo, upright, unmirrored and level; the measuring window stays."));
        let reset = match modified {
            true => reset.on_click(cx.listener(|this, _e, _w, cx| this.choose_crop(super::choices::Choice::Reset, cx))),
            false => reset.invisible(),
        };
        let head = div().flex().items_center().gap(px(theme::SPACE_SM)).text_size(px(theme::LABEL_SIZE)).text_color(c(theme::TEXT));
        let head = head.child(div().flex_1().child(tr("Kept"))).child(reset).child(kept);
        let copy = ds::flat("copy-crop", None, tr("Copy Crop"), false, true).flex_1();
        let copy = copy.told(tr("Copies this photo's crop: its frame, ratio, angle, turns, mirrors and measuring window.")).on_click(cx.listener(|this, _e, _w, cx| {
            this.store.copy_framing();
            cx.notify();
        }));
        let on = match self.reach().len() {
            1 => tr("Pastes the copied crop on this photo.").to_string(),
            n => tr("Pastes the copied crop on the {} selected photos.").replacen("{}", &n.to_string(), 1),
        };
        let paste = ds::flat("paste-crop", None, tr("Paste Crop"), false, can).flex_1().told(on).when(can, |k| k.on_click(cx.listener(|this, _e, _w, cx| this.paste_framing(false, cx))));
        let roll = ds::flat("paste-crop-roll", None, tr("Paste Crop to Roll"), false, can).told(tr("Pastes the copied crop on every photo prepared with this roll."));
        let roll = roll.when(can, |k| k.on_click(cx.listener(|this, _e, _w, cx| this.paste_framing(true, cx))));
        let row = div().flex().gap(px(theme::SPACE_SM)).child(copy).child(paste);
        div().flex().flex_col().gap(px(theme::SPACE_SM)).px(px(theme::SPACE_MD)).py(px(theme::SPACE_MD)).child(head).child(row).child(roll)
    }

    /// The open photo's size kept in whole pixels, its own scan cut as its framing cuts it, which the crop's readout and
    /// its badge say; none until a render of that photo lands.
    pub fn kept_size(&self, cx: &Context<Self>) -> Option<(f64, f64)> {
        // A contact sheet's landing carries the open photo's path and the sheet's size.
        let scan = self.canvas.read(cx).shown.as_ref().filter(|l| l.path == self.path() && l.contact.is_none()).map(|l| l.scan)?;
        Some(self.settings().geometry.kept_pixels(scan))
    }

    /// The copied crop on the open photo or the gallery's selection, or on every photo prepared with the open one's
    /// roll, one step; each photo it reached drawn again.
    pub fn paste_framing(&mut self, roll: bool, cx: &mut Context<Self>) {
        let mut targets = self.reach();
        if roll {
            let Some(open) = self.editing.then(|| self.path().to_string()) else { return };
            let members = self.store.roll_key().map(|k| self.store.measured_with(k)).unwrap_or_default();
            targets.extend(members.into_iter().filter(|m| *m != open));
        }
        let (shown, size) = (self.path().to_string(), self.scan(cx).filter(|_| self.editing));
        let rewritten = self.store.paste_framing(&targets, move |p| size.filter(|_| p == shown));
        // Its count is said unless the paste failed, whose failure it would otherwise replace.
        let failed = self.store.failure.is_some();
        self.pasted(cx);
        if roll && rewritten > 0 && !failed {
            self.told_step(oni_i18n::tr("Paste to Roll"), trn("Crop pasted on one photo.", "Crop pasted on {n} photos of the roll.", rewritten as u64).to_string());
        }
        if !self.editing {
            targets.iter().for_each(|t| self.gallery.drawer.ask_first(t));
        }
    }
}
