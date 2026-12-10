//! Per-Channel Levels, the Roll tab's last block, as the app lays it: R, G and B over the channel's input histogram,
//! its five handles on one track under it, a dashed mark over each, and their values in a row.

use crate::histogram::HistogramView;
use crate::studio::Studio;
use crate::theme::{self, c};
use crate::{ds, geom};
use gpui::{AnyElement, Context, Entity, MouseButton, MouseDownEvent, div, hsla, prelude::*};
use crate::theme::px;
use oni_core::Command;
use oni_i18n::tr;
use oni_params::levels::{self, CHANNELS, Grip};

/// The block's name, which its fold and its help read.
pub const LEVELS: &str = oni_i18n::marked("Per-Channel Levels");
/// The drag the track's hand holds, read by the panel's drag.
pub const TRACK: &str = "levels";
/// The plot's height, as the app's histogram blocks.
const PLOT: f32 = 96.0;
/// How near a press must land to a knob's centre to catch it.
const GRAB: f32 = 12.0;

/// The block's state: the channel shown, the handle held, the plot of the channel's input.
pub struct LevelsState {
    pub tab: usize,
    pub held: Option<Grip>,
    pub plot: Entity<HistogramView>,
}

impl LevelsState {
    pub fn new<T>(cx: &mut Context<T>) -> LevelsState {
        let plot = cx.new(|_| HistogramView::new(width(), PLOT));
        LevelsState { tab: 0, held: None, plot }
    }
}

/// The plot's and the track's width: the panel's less its block's margins and half a knob each side.
fn width() -> f32 {
    theme::PANEL_WIDTH - 2.0 * theme::SPACE_MD - theme::KNOB_WIDTH
}

impl Studio {
    /// The block, its Reset over it while a channel's window stands off its rest.
    pub fn levels_block(&self, cx: &Context<Self>) -> AnyElement {
        let s = self.settings();
        let marked = levels::marked(s);
        let reset = marked.contains(&true).then(|| {
            let key = ds::mini("reset-levels", None, Some(tr("Reset").into()), true);
            key.on_click(cx.listener(|this, _e, _w, cx| {
                cx.stop_propagation();
                let rest = levels::rest(this.settings());
                this.command(Command::Write(Box::new(rest)), cx);
            }))
        });
        self.own_block(LEVELS, reset, self.levels_body(marked, cx), cx)
    }

    fn levels_body(&self, marked: [bool; 3], cx: &Context<Self>) -> AnyElement {
        let (s, channel) = (self.settings(), CHANNELS[self.levels.tab.min(2)]);
        let tabs = [oni_i18n::marked("R"), oni_i18n::marked("G"), oni_i18n::marked("B")].into_iter().enumerate().map(|(i, letter)| {
            let dot = div().absolute().top(px(theme::SPACE_XS)).right(px(theme::SPACE_SM)).size(px(theme::SPACE_XS)).rounded_full().bg(c(theme::ACCENT));
            let tab = ds::segment(format!("levels-{letter}"), tr(letter), i == self.levels.tab).flex_1().when(marked[i], |d| d.child(dot));
            tab.on_click(cx.listener(move |this, _e, _w, cx| this.levels_tab(i, cx)))
        });
        let at = |g: Grip| (levels::place(s, channel, g) * width()).round();
        let dashes = |x: f32| div().absolute().top_0().left(px(x)).h_full().w(px(1.0)).flex().flex_col().gap(px(3.0)).children((0..14).map(|_| div().h(px(4.0)).bg(c(theme::TEXT_TERTIARY))));
        let plot = div().relative().rounded(theme::radius_card()).overflow_hidden().child(self.levels.plot.clone()).children(Grip::ALL.map(|g| dashes(at(g))));
        let knob = |g: Grip| {
            let grey = hsla(0.0, 0.0, g.grey(), 1.0);
            let line = if g.grey() > 0.5 { c(theme::SOCKET) } else { c(theme::SELECTED) };
            let grip = || div().w(px(1.0)).h(px(12.0)).bg(line);
            let held = self.levels.held == Some(g);
            let face = div().w(px(theme::KNOB_WIDTH)).h(px(theme::SLIDER_HEIGHT)).rounded(px(5.0)).bg(grey).border_1().border_color(c(theme::SOCKET));
            let face = face.when(held, |d| d.border_color(c(theme::SELECTED))).flex().items_center().justify_center().gap(px(theme::SPACE_XS));
            div().absolute().top_0().left(px(at(g) - theme::KNOB_WIDTH / 2.0)).child(face.child(grip()).child(grip()))
        };
        let thick = theme::TRACK_HEIGHT;
        let half = theme::KNOB_WIDTH / 2.0;
        let rail = div().absolute().top(px((theme::SLIDER_HEIGHT - thick) / 2.0)).left(px(-half)).right(px(-half));
        let rail = rail.h(px(thick)).rounded(px(thick / 2.0)).bg(c(theme::RAIL));
        let track = div().id("levels-track").relative().w(px(width())).h(px(theme::SLIDER_HEIGHT)).cursor_pointer().child(rail);
        let track = track.children(Grip::ALL.map(knob)).child(geom::probe(format!("track:{TRACK}")));
        let track = track.on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _w, cx| this.levels_press(e, cx)));
        let readouts = levels::readouts(s, channel).into_iter().enumerate().map(|(i, (name, value))| {
            let cell = div().flex_1().flex().flex_col().gap(px(2.0)).text_size(px(theme::CAPTION_SIZE));
            let cell = match i {
                0 => cell.items_start(),
                4 => cell.items_end(),
                _ => cell.items_center(),
            };
            cell.child(div().text_color(c(theme::TEXT_SECONDARY)).child(tr(name))).child(div().text_color(c(theme::TEXT)).child(value))
        });
        let lane = div().flex().flex_col().gap(px(theme::SPACE_XS / 2.0)).child(plot).child(track);
        let body = div().px(px(theme::KNOB_WIDTH / 2.0)).flex().flex_col().gap(px(theme::SPACE_SM)).child(ds::segmented().children(tabs)).child(lane);
        body.child(div().flex().gap(px(2.0)).children(readouts)).into_any_element()
    }

    fn levels_tab(&mut self, tab: usize, cx: &mut Context<Self>) {
        self.levels.tab = tab;
        let focus = CHANNELS[tab].histogram_channel();
        self.levels.plot.update(cx, |p, cx| p.focus(focus, cx));
        cx.notify();
    }

    /// A press on the track catches the handle under it, the front one first; a double click lays its rest alone.
    fn levels_press(&mut self, e: &MouseDownEvent, cx: &mut Context<Self>) {
        let Some(b) = geom::get(&format!("track:{TRACK}")) else { return };
        let (s, channel) = (self.settings(), CHANNELS[self.levels.tab.min(2)]);
        let x = f32::from(e.position.x - b.origin.x);
        let caught = Grip::ALL.iter().rev().copied().find(|g| (levels::place(s, channel, *g) * width() - x).abs() <= GRAB);
        let Some(grip) = caught else { return };
        if e.click_count >= 2 {
            let rest = levels::rested(s, channel, grip);
            return self.command(Command::Write(Box::new(rest)), cx);
        }
        self.store.hold();
        (self.levels.held, self.drag) = (Some(grip), Some(TRACK));
        cx.notify();
    }

    /// The handle held moved to `at` of the track.
    pub fn levels_slide(&mut self, at: f32, cx: &mut Context<Self>) {
        let Some(grip) = self.levels.held else { return };
        let channel = CHANNELS[self.levels.tab.min(2)];
        let next = levels::moved(self.settings(), channel, grip, at);
        if next.levels != self.settings().levels {
            self.command(Command::Write(Box::new(next)), cx);
        }
    }

    /// The hand off the track: its moves one step of the history.
    pub fn levels_release(&mut self) {
        if self.levels.held.take().is_some() {
            self.store.release();
        }
    }

    /// The block's input histogram landed with a render.
    pub fn levels_counted(&mut self, h: oni_measure::histogram::Histogram, cx: &mut Context<Self>) {
        let focus = CHANNELS[self.levels.tab.min(2)].histogram_channel();
        self.levels.plot.update(cx, |p, cx| {
            p.focus(focus, cx);
            p.counted(h, cx);
        });
    }

    /// Whether the renders read the block's input: it is open on the Roll tab.
    pub fn levels_wanted(&self) -> bool {
        self.tab == oni_params::Tab::Roll && !self.block_folded(LEVELS)
    }

    /// A script's hand: `grip` of channel `tab` laid at `at` of the track, or at its rest where `at` is none.
    pub fn levels_step(&mut self, tab: usize, grip: &str, at: Option<f32>, cx: &mut Context<Self>) {
        let Some(grip) = Grip::ALL.into_iter().find(|g| g.name().eq_ignore_ascii_case(grip)) else { return };
        self.levels_tab(tab.min(2), cx);
        let s = self.settings();
        let next = match at {
            Some(at) => levels::moved(s, CHANNELS[tab.min(2)], grip, at),
            None => levels::rested(s, CHANNELS[tab.min(2)], grip),
        };
        self.command(Command::Write(Box::new(next)), cx);
    }
}

