//! The column from the window step on: the step's title under its help and what to do, the roll's measured frames on a
//! slider and a pager, its demo, then Cancel at the left, Back and PREPARE ROLL at the right, the commit under them
//! where one row cannot hold the three; while it measures, its count as the title and Stop.

use crate::app::asking::Ask;
use crate::ds::rail::{self, Rail};
use crate::ds::theme::{self, c, px};
use crate::ds::{self, ask::Role, tip::Told};
use crate::prepare::window::Placing;
use crate::studio::Studio;
use gpui::{AnyElement, App, Context, Div, FontWeight, IntoElement, MouseButton, MouseDownEvent, Pixels, SharedString, div, prelude::*};
use oni_engine::prepare::Step;
use oni_i18n::tr;
use std::sync::atomic::Ordering;

/// The frames' rail, which the column's drag follows as the flat-field's.
pub const FRAMES: &str = "prepare.frame";

impl Studio {
    /// The step's panel: its head, its frames, its foot.
    pub fn roll_panel(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let measuring = self.prepare.progress;
        let help = crate::help::card::Card {
            subject: oni_i18n::marked("Measuring Window"),
            note: tr("Lay the window on the picture's edges, off the film's border and the holder. A border caught inside skews the whole roll, most often washing it out.").into(),
            page: None,
        };
        let heading = match measuring {
            Some((done, total)) => oni_i18n::tr!("Measuring {done} of {total}…", done = done, total = total),
            None => tr(Step::Window.title()).to_string(),
        };
        let heading = div().text_size(px(theme::TITLE_SIZE)).line_height(px(theme::TITLE_LINE)).font_weight(FontWeight::SEMIBOLD).text_color(c(theme::TEXT)).child(heading);
        let title = div().flex().items_center().gap(px(theme::SPACE_SM)).child(heading).child(ds::help_mark("help-prepare-window", help));
        let head = div().flex().flex_col().gap(px(theme::SPACE_XS)).p(px(theme::SPACE_MD)).border_b_1().border_color(c(theme::SEPARATOR));
        let detail = measuring.is_none().then(|| ds::note(tr(Step::Window.detail(self.prepare.film)), false));
        let head = head.child(title).children(detail);
        let free = measuring.is_none();
        let frames = ds::section(oni_i18n::marked("Frames")).child(self.frames_slider(free, cx)).child(self.pager(free, cx));
        let body = ds::scroller::scrolled("prepare-panel", div().child(frames).children(self.tutorial_section(cx))).flex_1().min_h_0();
        vec![head.into_any_element(), body.into_any_element(), self.panel_foot(cx).into_any_element()]
    }

    /// The status line's words while a roll is prepared; none off the window step and the measure.
    pub fn prepare_status(&self) -> Option<String> {
        if self.prepare.placing.is_none() && !self.prepare.busy() {
            return None;
        }
        let writing = self.prepare.writing.as_ref().map(|(done, total)| (done.load(Ordering::Relaxed), *total));
        let frames = self.measured_frames();
        let settled = frames.iter().filter(|f| self.gallery.tiles.made(f)).count();
        Some(said(writing, self.prepare.laying, self.prepare.progress, (settled, frames.len())))
    }

    /// The slider through the roll's measured frames, a tick a frame, its knob on the frame the card shows.
    fn frames_slider(&self, enabled: bool, cx: &Context<Self>) -> Div {
        let (count, shown) = (self.measured_frames().len(), self.prepare.placing.map_or(0, |p| p.shown));
        let at = |i: usize| if count > 1 { i as f32 / (count - 1) as f32 } else { 0.5 };
        let levels = if count <= theme::FRAME_TICKS { (0..count).map(at).collect() } else { Vec::new() };
        let track = rail::rail(FRAMES, Rail { at: oni_params::Shown::Same(at(shown)), rest: Vec::new(), levels, ground: None });
        let track = track.when(enabled, |t| {
            t.on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _w, cx| {
                this.prepare.digitised.sliding = Some(FRAMES);
                this.slide_frames(e.position.x, cx);
            }))
        });
        let key = |up: bool| rail::nudge(FRAMES, up).when(enabled, |k| k.on_click(cx.listener(move |this, _e, _w, cx| this.show_frame(if up { 1 } else { -1 }, cx))));
        let value = rail::value(FRAMES, format!("{} / {count}", shown + 1).into());
        let row = rail::row(FRAMES, SharedString::from(tr("Frame")), value, key(false), track, key(true));
        let follow = self.prepare_follow(cx);
        row.when(!enabled, |r| r.opacity(theme::DISABLED)).children(follow)
    }

    /// The frame nearest the hand along the frames' rail, laid at once.
    pub(crate) fn slide_frames(&mut self, x: Pixels, cx: &mut Context<Self>) {
        let (Some(b), Some(p)) = (crate::ds::geom::get(&format!("track:{FRAMES}")), self.prepare.placing) else { return };
        let t = f64::from((x - b.origin.x) / b.size.width).clamp(0.0, 1.0);
        let wanted = (t * self.measured_frames().len().saturating_sub(1) as f64).round() as isize;
        self.frame_shown(wanted - p.shown as isize, false, cx);
    }

    /// The measured frame's name between the square keys to the one before and the one after.
    fn pager(&self, enabled: bool, cx: &Context<Self>) -> Div {
        let frames = self.measured_frames();
        let (count, shown) = (frames.len(), self.prepare.placing.map_or(0, |p| p.shown));
        let name = frames.get(shown).map(|p| oni_library::paths::name(p)).unwrap_or_default();
        let key = |id: &'static str, glyph: &'static str, tip: &str, by: isize, can: bool| {
            let key = ds::flat(id, Some(glyph), "", false, enabled && can).w(px(theme::KEY_LARGE)).told(tip.to_string());
            key.when(enabled && can, |k| k.on_click(cx.listener(move |this, _e, _w, cx| this.show_frame(by, cx))))
        };
        let name = div().flex_1().min_w_0().truncate().text_center().text_size(px(theme::LABEL_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(name);
        let row = div().flex().items_center().gap(px(theme::SPACE_SM)).pt(px(theme::SPACE_SM));
        let previous = key("frame-previous", "chevron-left", tr("Previous Frame"), -1, shown > 0);
        row.child(previous).child(name).child(key("frame-next", "chevron-right", tr("Next Frame"), 1, shown + 1 < count))
    }

    /// Cancel at the left, Stop while measuring; Back and the step's keycap at the right, Measuring… and no Back while it
    /// measures, out of reach while no frame is measured; the keycap across the column under the others where one row
    /// cannot hold them.
    fn panel_foot(&self, cx: &Context<Self>) -> Div {
        let measuring = self.prepare.progress.is_some();
        let words = (if measuring { tr("Stop") } else { tr("Cancel") }, tr("Back"), if measuring { tr("Measuring…") } else { tr("PREPARE ROLL") });
        let cancel = ds::cap("prepare-cancel", None, words.0, theme::KEYCAP, self.prepare.writing.is_none());
        let cancel = cancel.told(tr("Escape")).on_click(cx.listener(|this, _e, _w, cx| this.roll_cancel(cx)));
        let back = (!measuring).then(|| ds::cap("window-back", None, words.1, theme::KEYCAP, true).on_click(cx.listener(|this, _e, _w, cx| this.window_back(cx))));
        // A double click's second press measures nothing: its first laid this step from the film step's key.
        let go = ds::cap("prepare-roll", None, words.2, theme::ACCENT, !measuring && !self.measured_frames().is_empty());
        let go = go.on_click(cx.listener(|this, e: &gpui::ClickEvent, _w, cx| if e.click_count() < 2 { this.prepare_roll(cx) }));
        let widths: Vec<f32> = [Some(words.0), back.is_some().then_some(words.1), Some(words.2)].into_iter().flatten().map(|w| cap_width(cx, w)).collect();
        let foot = div().flex().flex_col().gap(px(theme::SPACE_SM)).p(px(theme::SPACE_MD)).border_t_1().border_color(c(theme::SEPARATOR));
        let row = div().flex().items_center().gap(px(theme::SPACE_SM)).child(cancel).child(div().flex_1()).children(back);
        match stacked(&widths, theme::PANEL_WIDTH - 2.0 * theme::SPACE_MD) {
            true => foot.child(row).child(go.w_full()),
            false => foot.child(row.child(go)),
        }
    }

    /// Back: the film step again, the window drawn kept for the step after it.
    pub fn window_back(&mut self, cx: &mut Context<Self>) {
        if !self.prepare.busy() {
            self.prepare.drawn = self.prepare.placing.take().map(|p| p.window);
            self.save_draft(cx);
            cx.notify();
        }
    }

    /// Cancel, Escape and the bar's Back: Stop while the roll measures; else the roll left for where its Prepare was
    /// asked, asked first while it holds a window drawn, which leaving drops.
    pub fn roll_cancel(&mut self, cx: &mut Context<Self>) {
        if self.prepare.progress.is_some() {
            self.prepare.stop.store(true, Ordering::Relaxed);
            return cx.notify();
        }
        let Some(p) = self.prepare.placing else { return };
        if p.window == self.prepare.laid.unwrap_or(Placing::default().window) {
            return self.drop_roll(cx);
        }
        let message = tr("The measuring window drawn is dropped, and the roll opens again on its first step.");
        let asked = Ask::confirm(tr("Discard This Roll's Preparation?"), message, tr("Discard"), Role::Destructive);
        self.ask(asked, |this, at, cx| if at == Some(0) { this.drop_roll(cx) }, cx);
    }

    /// The window step left, nothing of it kept: its draft dropped, a roll waiting on it back on its film step, one
    /// prepared on the gallery, or on the editor again where Prepare the Roll… was asked from it.
    pub fn drop_roll(&mut self, cx: &mut Context<Self>) {
        if self.prepare.busy() {
            return;
        }
        (self.prepare.placing, self.prepare.drawn, self.prepare.asked, self.prepare.laid) = (None, None, false, None);
        // The triplets a grouping held name passes no measure will join.
        oni_library::rgb_passes::release();
        self.drop_draft(cx);
        if std::mem::take(&mut self.prepare.from_editor) {
            self.edit(cx);
        }
        cx.notify();
    }
}

/// A keycap's width at rest: its legend in capitals between its pads, never under its height.
fn cap_width(cx: &App, legend: &str) -> f32 {
    let system = cx.text_system();
    let font = system.resolve_font(&gpui::Font { weight: FontWeight::BOLD, ..gpui::font(theme::FAMILY) });
    let upper = legend.to_uppercase();
    let signs = upper.chars().filter_map(|ch| system.advance(font, gpui::px(theme::CAPTION_SIZE), ch).ok());
    let words: f32 = signs.map(|a| f32::from(a.width)).sum();
    (words.ceil() + 2.0 * theme::CAP_PAD).max(theme::CAP_HEIGHT)
}

/// What the status line says of a roll prepared, the first work under way counted: its frames written, its automatic
/// modes, its measure, else the thumbnails its frames still wait on; nothing once every one stands.
fn said(writing: Option<(usize, usize)>, laying: Option<(usize, usize)>, measuring: Option<(usize, usize)>, (settled, frames): (usize, usize)) -> String {
    match (writing, laying, measuring) {
        (Some((done, total)), ..) => tr!("Writing the roll · {done} of {total}", done = done.min(total), total = total),
        (None, Some((done, total)), _) => tr!("Automatic modes · {done} of {total}", done = done, total = total),
        (None, None, Some((done, total))) => tr!("Measuring the roll · {done} of {total}", done = done, total = total),
        _ if settled < frames => tr!("Loading the roll's thumbnails · {settled} of {total}", settled = settled, total = frames),
        _ => String::new(),
    }
}

/// Whether keys of `widths` take two rows in `room`: each a gap apart, the first two two gaps, as what leaves never reads
/// as one group with what commits.
fn stacked(widths: &[f32], room: f32) -> bool {
    widths.iter().sum::<f32>() + widths.len() as f32 * theme::SPACE_SM > room
}

#[cfg(test)]
mod tests {
    use super::{said, stacked};

    /// The writing counts before all, then the modes, the measure, the thumbnails; twin: every thumbnail made says nothing.
    #[test]
    fn the_status_says_the_first_work_under_way_counted() {
        assert_eq!(said(Some((12, 10)), Some((3, 10)), Some((10, 10)), (0, 10)), "Writing the roll · 10 of 10", "a count never passes its total");
        assert_eq!(said(None, Some((3, 10)), Some((10, 10)), (0, 10)), "Automatic modes · 3 of 10");
        assert_eq!(said(None, None, Some((4, 10)), (0, 10)), "Measuring the roll · 4 of 10");
        assert_eq!(said(None, None, None, (7, 10)), "Loading the roll's thumbnails · 7 of 10");
        assert_eq!(said(None, None, None, (10, 10)), "");
    }

    /// Three keys fitting the room stay on one row; twin: a commit a point too wide takes the second row.
    #[test]
    fn the_foot_stacks_its_commit_once_one_row_cannot_hold_the_three() {
        let room = 248.0;
        assert!(!stacked(&[72.0, 64.0, 88.0], room), "72 + 64 + 88 and three gaps of 8 make 248");
        assert!(stacked(&[72.0, 64.0, 89.0], room));
        assert!(stacked(&[96.0, 80.0, 180.0], room), "a long commit, as French's, goes under");
    }
}
