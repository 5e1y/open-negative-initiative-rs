//! Per-Channel Levels' plot, laid by the panel as any parameter: R, G and B over the channel's input histogram on its
//! recessed screen, five handles on one sunk rail under it, a dashed mark over each, and their values in a row.

mod hand;

use crate::ds;
use crate::ds::geom;
use crate::ds::keycap::{sense, touch};
use crate::ds::motion;
use crate::ds::plot::{self, Stroke};
use crate::ds::rail;
use crate::ds::theme::{self, c, px};
use crate::editor::histogram::{self, HistogramView};
use crate::studio::Studio;
use gpui::{AnyElement, Context, Div, Entity, MouseButton, MouseDownEvent, ScrollEvent, Stateful, div, hsla, prelude::*};
use oni_i18n::tr;
use oni_params::levels::{self, CHANNELS, Grip};
use oni_settings::PipelineSettings;
use oni_settings::levels::LevelsChannel;
use std::cell::RefCell;

/// The drag the track's hand holds, read by the panel's drag.
pub const TRACK: &str = "levels";
/// The plot's height.
const PLOT: f32 = 96.0;
/// How near the pointer must be to a knob's centre to catch it, to scroll it first, or to grow it.
const GRAB: f32 = 12.0;

/// The block's state: the channel shown, the handle held, the plot of the channel's input.
pub struct LevelsState {
    pub tab: usize,
    held: Option<hand::Held>,
    pub plot: Entity<HistogramView>,
    /// Whether the open photo's file holds 256 levels a channel at most, read once a photo.
    low: RefCell<Option<(String, bool)>>,
}

impl LevelsState {
    pub fn new<T>(cx: &mut Context<T>) -> LevelsState {
        let plot = cx.new(|_| HistogramView::on_screen(width(), PLOT));
        LevelsState { tab: 0, held: None, plot, low: RefCell::new(None) }
    }
}

/// The plot's and the track's width: the panel's less its block's margins and half a knob each side.
fn width() -> f32 {
    theme::PANEL_WIDTH - 2.0 * theme::SPACE_MD - theme::KNOB_WIDTH
}

/// A handle's name in its probes and motions.
fn key(g: Grip) -> String {
    format!("levels-{}", g.name().to_lowercase())
}

impl Studio {
    pub fn levels_body(&self, cx: &Context<Self>) -> AnyElement {
        let (s, channel) = (self.settings(), self.levels_channel());
        let marked = levels::marked(s);
        let tabs = [oni_i18n::marked("R"), oni_i18n::marked("G"), oni_i18n::marked("B")].into_iter().enumerate().map(|(i, letter)| {
            let dot = div().absolute().top(px(theme::SPACE_XS)).right(px(theme::SPACE_SM)).size(px(theme::SPACE_XS)).rounded_full().bg(c(theme::ACCENT));
            let tab = ds::segment(format!("levels-{letter}"), tr(letter), i == self.editor.panel.levels.tab).flex_1().when(marked[i], |d| d.child(dot));
            tab.on_click(cx.listener(move |this, _e, _w, cx| this.levels_tab(i, cx)))
        });
        let (places, moving) = self.levels_shown(s, channel);
        let xs = places.map(|p| (p * width()).round());
        let marks = xs.iter().map(|&x| Stroke { dash: Some(theme::MARKER_DASH), ..Stroke::new(vec![(f64::from(x), 0.0), (f64::from(x), f64::from(PLOT))], c(theme::MARKER), 1.0) });
        let over = [self.editor.panel.levels.plot.clone().into_any_element(), plot::overlay(marks.collect(), Vec::new()).into_any_element()];
        let screen = histogram::screen(width(), PLOT, true, over);
        let readouts = levels::readouts(s, channel).into_iter().enumerate().map(|(i, (name, value))| {
            let cell = div().flex_1().flex().flex_col().gap(px(theme::SPACE_XXS)).text_size(px(theme::CAPTION_SIZE));
            let cell = match i {
                0 => cell.items_start(),
                4 => cell.items_end(),
                _ => cell.items_center(),
            };
            cell.child(div().text_color(c(theme::TEXT_SECONDARY)).child(tr(name))).child(div().text_color(c(theme::TEXT)).child(value))
        });
        let lane = div().flex().flex_col().gap(px(theme::SPACE_XXS)).child(screen).child(self.levels_track(xs, cx));
        let tabs = self.keyed(ds::segmented().children(tabs), "levels-tabs", vec![true; 3], Some(self.editor.panel.levels.tab), |this, i, _w, cx| this.levels_tab(i, cx), cx);
        let body = div().px(px(theme::KNOB_WIDTH / 2.0)).flex().flex_col().gap(px(theme::SPACE_SM)).child(tabs).child(lane);
        let body = body.child(div().flex().gap(px(theme::SPACE_XXS)).children(readouts)).children(self.low_precision().then(badge));
        body.children(moving.then(motion::next_frame)).into_any_element()
    }

    /// The track under the plot: the rail sunk across the travel and half a knob past either end, deepening under the
    /// hand, its five handles over it, the ends in front, each growing as the pointer nears it or the hand holds it.
    fn levels_track(&self, xs: [f32; 5], cx: &Context<Self>) -> Stateful<Div> {
        let held = self.editor.panel.levels.held.map(|h| h.grip);
        let half = theme::KNOB_WIDTH / 2.0;
        let well = rail::well(TRACK, rail::handled(TRACK, held.is_some()), div().bg(c(theme::RAIL)));
        let zones = Grip::ALL.into_iter().zip(xs).map(|(g, x)| {
            let zone = div().absolute().top_0().bottom_0().left(px(x - GRAB)).w(px(2.0 * GRAB)).child(sense(format!("{}:near", key(g)).into(), false));
            if held.is_some() { zone.cursor_grabbing() } else { zone.cursor_grab() }
        });
        let knobs = Grip::ALL.into_iter().zip(xs).map(|(g, x)| {
            let near = touch(&format!("{}:near", key(g)), true).over;
            let knob = rail::handle(&key(g), hsla(0.0, 0.0, g.grey(), 1.0), near || held == Some(g)).child(geom::probe(format!("knob:{}", key(g))));
            div().absolute().top_0().left(px(x)).child(knob)
        });
        let travel = div().absolute().top_0().bottom_0().left(px(half)).right(px(half)).child(geom::probe(format!("track:{TRACK}")));
        let travel = travel.children(zones).children(knobs);
        let track = div().id("levels-track").relative().ml(px(-half)).w(px(width() + theme::KNOB_WIDTH)).h(px(theme::SLIDER_HEIGHT));
        let track = track.child(well).child(travel).when(held.is_some(), |d| d.cursor_grabbing());
        let track = track.on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _w, cx| this.levels_press(e, cx)));
        track.on_scroll(cx.listener(|this, e: &ScrollEvent, _w, cx| this.levels_scroll(e, cx)))
    }

    /// Each handle's place shown, and whether one still moves: the hand's handle, a scroll's and a photo just opened
    /// laid at once, the others sprung to a value come from elsewhere, the other channel's or the held handle's push.
    fn levels_shown(&self, s: &PipelineSettings, channel: LevelsChannel) -> ([f32; 5], bool) {
        let (held, scrolling) = (self.editor.panel.levels.held.map(|h| h.grip), self.editor.panel.grip.scrolling());
        let shown = Grip::ALL.map(|g| rail::knob_at(&key(g), levels::place(s, channel, g), scrolling || held == Some(g)));
        (shown.map(|k| k.at), shown.iter().any(|k| k.moving))
    }

    /// Whether the open photo's file holds 256 levels a channel at most, its header read once a photo.
    pub(crate) fn low_precision(&self) -> bool {
        let mut low = self.editor.panel.levels.low.borrow_mut();
        match low.as_ref() {
            Some((path, read)) if path == self.path() => *read,
            _ => {
                let read = oni_decode::is_low_precision(std::path::Path::new(self.path()));
                *low = Some((self.path().to_string(), read));
                read
            }
        }
    }

    fn levels_channel(&self) -> LevelsChannel {
        CHANNELS[self.editor.panel.levels.tab.min(2)]
    }

    fn levels_tab(&mut self, tab: usize, cx: &mut Context<Self>) {
        self.editor.panel.levels.tab = tab;
        let focus = CHANNELS[tab].histogram_channel();
        self.editor.panel.levels.plot.update(cx, |p, cx| p.focus(focus, cx));
        cx.notify();
    }

    /// The block's input histogram landed with a render.
    pub fn levels_counted(&mut self, h: oni_measure::histogram::Histogram, cx: &mut Context<Self>) {
        let focus = self.levels_channel().histogram_channel();
        self.editor.panel.levels.plot.update(cx, |p, cx| {
            p.focus(focus, cx);
            p.counted(h, cx);
        });
    }

    /// Whether the renders read the window's count: a plot counting it is open on the tab shown.
    pub fn levels_wanted(&self) -> bool {
        let counts = |p: &&oni_params::Param| p.drawn().is_some_and(|d| d.counts == Some(oni_params::Stage::Window));
        oni_params::all().iter().filter(counts).any(|p| p.tab == self.editor.tab && !self.block_folded(p.block))
    }
}

/// The warning under the block that the photo's file holds few levels, so its windows move in coarse steps.
fn badge() -> Div {
    let badge = div().px(px(theme::SPACE_SM)).py(px(theme::SPACE_XS)).rounded_full().bg(c(theme::AWAITED)).text_color(c(theme::ON_AWAITED));
    div().flex().child(badge.text_size(px(theme::CAPTION_SIZE)).child(tr("8-bit source — 256 levels per channel")))
}
