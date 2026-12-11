//! The column from the window step on: the step's title under its help and what to do, the roll's frames on a slider
//! and a pager, then Cancel at the left, Back and PREPARE ROLL at the right; Stop and Measuring… while it measures.

use crate::app::asking::Ask;
use crate::ds::rail::{self, Rail};
use crate::ds::theme::{self, c, px};
use crate::ds::{self, ask::Role, tip::Told};
use crate::prepare::window::Placing;
use crate::studio::Studio;
use gpui::{AnyElement, Context, Div, IntoElement, MouseButton, MouseDownEvent, Pixels, SharedString, div, prelude::*};
use oni_engine::prepare::Step;
use oni_i18n::tr;
use std::sync::atomic::Ordering;

/// The frames' rail, which the column's drag follows as the flat-field's.
pub const FRAMES: &str = "prepare.frame";

impl Studio {
    /// The step's panel: its head, its frames, its foot.
    pub fn roll_panel(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let measuring = self.prepare.progress.is_some();
        let help = crate::help::card::Card {
            subject: oni_i18n::marked("Measuring Window"),
            note: tr("Keep the window inside the picture, off the film's border and the holder. A border caught inside skews the whole roll, most often washing it out.").into(),
            page: None,
        };
        let title = div().flex().items_center().gap(px(theme::SPACE_SM)).child(ds::title(tr(Step::Window.title()))).child(ds::help_mark("help-prepare-window", help));
        let head = div().flex().flex_col().gap(px(theme::SPACE_XS)).p(px(theme::SPACE_MD)).border_b_1().border_color(c(theme::SEPARATOR));
        let head = head.child(title).child(ds::note(tr(Step::Window.detail(self.prepare.film)), false)).children(self.measure_said());
        let frames = ds::section(oni_i18n::marked("Frames")).child(self.frames_slider(!measuring, cx)).child(self.pager(!measuring, cx));
        let body = ds::scroller::scrolled("prepare-panel", frames).flex_1().min_h_0();
        vec![head.into_any_element(), body.into_any_element(), self.panel_foot(measuring, cx).into_any_element()]
    }

    /// What the measure does now: frames read of frames, the roll written, or the automatic modes laid; its share done.
    fn measure_said(&self) -> Option<Div> {
        let (done, total) = self.prepare.progress?;
        let said = match self.prepare.laying {
            _ if self.prepare.writing => tr("Writing the roll").to_string(),
            Some((laid, of)) => oni_i18n::tr!("Automatic modes · {n} of {m}", n = laid, m = of),
            None => oni_i18n::tr!("Measuring {done} of {total}…", done = done, total = total),
        };
        let share = match self.prepare.laying {
            _ if self.prepare.writing => 1.0,
            Some((laid, of)) => laid as f32 / of.max(1) as f32,
            None => done as f32 / total.max(1) as f32,
        };
        Some(div().flex().flex_col().gap(px(theme::SPACE_XS)).pt(px(theme::SPACE_SM)).child(ds::caption(said)).child(ds::progress(share)))
    }

    /// The slider through the roll's frames, a tick a frame, its knob on the frame the card shows.
    fn frames_slider(&self, enabled: bool, cx: &Context<Self>) -> Div {
        let (count, shown) = (self.paths.len(), self.prepare.placing.map_or(0, |p| p.shown));
        let at = |i: usize| if count > 1 { i as f32 / (count - 1) as f32 } else { 0.5 };
        let levels = if count <= theme::FRAME_TICKS { (0..count).map(at).collect() } else { Vec::new() };
        let track = rail::rail(FRAMES, Rail { at: at(shown), rest: Vec::new(), levels, ground: None });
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
        let wanted = (t * self.paths.len().saturating_sub(1) as f64).round() as isize;
        self.frame_shown(wanted - p.shown as isize, false, cx);
    }

    /// The frame's name between the keys to the one before and the one after.
    fn pager(&self, enabled: bool, cx: &Context<Self>) -> Div {
        let (count, shown) = (self.paths.len(), self.prepare.placing.map_or(0, |p| p.shown));
        let name = self.paths.get(shown).map(|p| oni_library::paths::name(p)).unwrap_or_default();
        let key = |id: &'static str, glyph: &'static str, by: isize, can: bool| {
            let key = ds::mini(id, None, Some(glyph.into()), enabled && can);
            key.when(enabled && can, |k| k.on_click(cx.listener(move |this, _e, _w, cx| this.show_frame(by, cx))))
        };
        let name = div().flex_1().min_w_0().truncate().text_center().text_size(px(theme::LABEL_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(name);
        let row = div().flex().items_center().gap(px(theme::SPACE_SM)).pt(px(theme::SPACE_SM));
        row.child(key("frame-previous", "‹", -1, shown > 0)).child(name).child(key("frame-next", "›", 1, shown + 1 < count))
    }

    /// Cancel at the left, Stop while measuring; Back and the step's keycap at the right, Measuring… while it measures.
    fn panel_foot(&self, measuring: bool, cx: &Context<Self>) -> Div {
        let cancel = ds::cap("prepare-cancel", None, if measuring { tr("Stop") } else { tr("Cancel") }, theme::KEYCAP, !self.prepare.writing);
        let cancel = cancel.told(tr("Escape")).on_click(cx.listener(|this, _e, _w, cx| this.roll_cancel(cx)));
        let back = ds::cap("window-back", None, tr("Back"), theme::KEYCAP, !measuring).on_click(cx.listener(|this, _e, _w, cx| this.window_back(cx)));
        let commit = if measuring { tr("Measuring…") } else { tr("PREPARE ROLL") };
        // The film step's key lies under this one: a double click there laid this step, its second press no measure.
        let go = ds::cap("prepare-roll", None, commit, theme::ACCENT, !measuring);
        let go = go.on_click(cx.listener(|this, e: &gpui::ClickEvent, _w, cx| if e.click_count() < 2 { this.prepare_roll(cx) }));
        let right = div().flex().gap(px(theme::SPACE_SM)).child(back).child(go);
        div().flex().justify_between().p(px(theme::SPACE_MD)).border_t_1().border_color(c(theme::SEPARATOR)).child(cancel).child(right)
    }

    /// Back: the film step again, the window drawn kept for the step after it.
    pub fn window_back(&mut self, cx: &mut Context<Self>) {
        if !self.prepare.busy() {
            self.prepare.drawn = self.prepare.placing.take().map(|p| p.window);
            self.save_draft(cx);
            cx.notify();
        }
    }

    /// Cancel and Escape: Stop while the roll measures; else the window step left, asked first while it holds a window
    /// drawn, which leaving drops.
    pub fn roll_cancel(&mut self, cx: &mut Context<Self>) {
        if self.prepare.progress.is_some() {
            self.prepare.stop.store(true, Ordering::Relaxed);
            return cx.notify();
        }
        let Some(p) = self.prepare.placing else { return };
        if p.window == Placing::default().window {
            return self.drop_roll(cx);
        }
        let message = tr("The measuring window drawn is dropped, and the roll opens again on its first step.");
        let asked = Ask::confirm(tr("Discard This Roll's Preparation?"), message, tr("Discard"), Role::Destructive);
        self.ask(asked, |this, at, cx| if at == Some(0) { this.drop_roll(cx) }, cx);
    }

    /// The window step left, nothing of it kept: its draft dropped, the roll back on its first step.
    pub fn drop_roll(&mut self, cx: &mut Context<Self>) {
        if self.prepare.busy() {
            return;
        }
        (self.prepare.placing, self.prepare.drawn) = (None, None);
        self.drop_draft(cx);
        cx.notify();
    }
}
