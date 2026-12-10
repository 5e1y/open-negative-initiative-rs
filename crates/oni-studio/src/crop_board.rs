//! Copy Crop, Paste Crop and Paste Crop to Roll, atop the Crop tab as the app's: the framing whole (frame, ratio, angle,
//! turns, mirrors and measuring window) carried, the open photo's fitted inside its own scan; and the window's own pair.

use crate::ds::{self, Told};
use crate::theme::c;
use crate::studio::Studio;
use crate::theme;
use gpui::{Context, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div, prelude::FluentBuilder};
use crate::theme::px;
use oni_core::Command;
use oni_i18n::{tr, trn};
use oni_settings::frame::Geometry;

impl Studio {
    pub fn crop_board(&self, cx: &Context<Self>) -> impl IntoElement {
        let can = self.store.has_copied_framing();
        let full = self.canvas.read(cx).shown.as_ref().map(|s| s.full);
        let kept = full.map(|f| self.settings().geometry.kept_pixels(f)).map(|(w, h)| format!("{w:.0} × {h:.0} px"));
        let badge = div().px(px(theme::SPACE_SM)).py(px(2.0)).rounded(theme::radius_badge()).bg(c(theme::FLAT));
        let badge = badge.text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_SECONDARY)).children(kept);
        let g = self.settings().geometry;
        let reset = (Geometry::reset_keeping(&g) != g).then(|| {
            let key = ds::mini("crop-reset", None, Some(tr("Reset").into()), true)
                .told(tr("Puts the crop at rest: the whole photo, upright, unmirrored and level; the measuring window stays."));
            key.on_click(cx.listener(|this, _e, _w, cx| {
                if let Some(m) = oni_params::mode::all().iter().copied().find(|m| m.id() == "crop.frame") {
                    this.choose_on_frame(m, "Reset", cx);
                }
            }))
        });
        let head = div().flex().items_center().gap(px(theme::SPACE_SM)).text_size(px(theme::LABEL_SIZE)).text_color(c(theme::TEXT_SECONDARY));
        let head = head.child(div().flex_1().child(tr("Kept"))).children(reset).child(badge);
        let copy = ds::flat("copy-crop", None, tr("Copy Crop"), false, true).flex_1();
        let copy = copy.told(tr("Copies this photo's crop: its frame, ratio, angle, turns, mirrors and measuring window.")).on_click(cx.listener(|this, _e, _w, cx| {
            this.store.copy_framing();
            cx.notify();
        }));
        let on = match self.targets().len() {
            1 => tr("Pastes the copied crop on this photo.").to_string(),
            n => tr("Pastes the copied crop on the {} selected photos.").replacen("{}", &n.to_string(), 1),
        };
        let paste = ds::flat("paste-crop", None, tr("Paste Crop"), false, can).flex_1().told(on).when(can, |k| k.on_click(cx.listener(|this, _e, _w, cx| this.paste_framing(false, cx))));
        let roll = ds::flat("paste-crop-roll", None, tr("Paste Crop to Roll"), false, can).told(tr("Pastes the copied crop on every photo prepared with this roll."));
        let roll = roll.when(can, |k| k.on_click(cx.listener(|this, _e, _w, cx| this.paste_framing(true, cx))));
        let row = div().flex().gap(px(theme::SPACE_SM)).child(copy).child(paste);
        let board = div().flex().flex_col().gap(px(theme::SPACE_SM)).px(px(theme::SPACE_MD)).py(px(theme::SPACE_MD)).child(head).child(row).child(roll);
        board.border_b_1().border_color(c(theme::SEPARATOR))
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
        // Its count is said once the paste has said any failure, which it would otherwise replace.
        self.pasted(cx);
        if roll && rewritten > 0 && self.notice.is_none() {
            self.notice = Some(trn("Crop pasted on one photo.", "Crop pasted on {n} photos of the roll.", rewritten as u64).to_string());
        }
        if !self.editing {
            targets.iter().for_each(|t| self.drawer.ask_first(t));
        }
    }

    /// Copy Window and Paste Window, the measuring window alone carried from one photo to another.
    pub fn window_board(&self, cx: &Context<Self>) -> impl IntoElement {
        let (placed, can) = (self.settings().geometry.measure_window.is_some(), self.window_board.is_some());
        let copy = ds::flat("copy-window", None, tr("Copy Window"), false, placed).flex_1().told(tr("Copy Measuring Window")).when(placed, |k| {
            k.on_click(cx.listener(|this, _e, _w, cx| {
                this.window_board = this.settings().geometry.measure_window;
                cx.notify();
            }))
        });
        let paste = ds::flat("paste-window", None, tr("Paste Window"), false, can).flex_1().told(tr("Paste Measuring Window")).when(can, |k| {
            k.on_click(cx.listener(|this, _e, _w, cx| {
                let mut next = this.settings().clone();
                next.geometry.measure_window = this.window_board;
                if next != *this.settings() {
                    this.command(Command::Write(Box::new(next)), cx);
                }
            }))
        });
        div().flex().gap(px(theme::SPACE_SM)).child(copy).child(paste)
    }
}
