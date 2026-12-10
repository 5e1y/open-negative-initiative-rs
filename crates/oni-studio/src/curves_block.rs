//! Curves and Saturation Curve, as the app lays them: a channel's tabs over a square plot, and the light's two ends
//! named over an equaliser of five points; both over the output's histogram, every point taken by the hand.

use crate::editors::{BAND_HEIGHT, CURVES, Held, SATURATION, SIDE, band_plot, local, square};
use crate::plot::{self, Disc, Stroke};
use crate::studio::Studio;
use crate::theme::{self, c, px};
use crate::{ds, geom};
use gpui::{AnyElement, Context, Hsla, MouseButton, MouseDownEvent, div, prelude::*};
use oni_i18n::tr;
use oni_params::curves;
use oni_settings::levels::LevelsChannel;

/// Samples of a drawn spline.
const STEPS: usize = 128;
/// A curve's point and a saturation point, in points across.
const DOT: f32 = 8.0;
const HANDLE: f32 = 10.0;
/// The plot's inks: its quarter lines, the handles at rest, the channels' own.
const QUARTER: u32 = 0xffffff1f;
const IDLE: u32 = 0xffffff8c;
const RED: u32 = 0xff453aff;
const GREEN: u32 = 0x30d158ff;
const BLUE: u32 = 0x0a84ffff;

fn tint(channel: LevelsChannel) -> Hsla {
    c(match channel {
        LevelsChannel::Red => RED,
        LevelsChannel::Green => GREEN,
        LevelsChannel::Blue => BLUE,
        _ => theme::TEXT,
    })
}

/// The tabs of a row, the hand's dot over each one whose own value stands off its rest.
fn tab(id: String, label: &'static str, on: bool, marked: bool) -> gpui::Stateful<gpui::Div> {
    let dot = div().absolute().top(px(theme::SPACE_XS)).right(px(theme::SPACE_SM)).size(px(theme::SPACE_XS)).rounded_full().bg(c(theme::ACCENT));
    ds::segment(id, tr(label), on).flex_1().when(marked, |d| d.child(dot))
}

/// A Reset over a block while it stands off its rest.
fn reset(id: &'static str, shown: bool, cx: &Context<Studio>, rest: fn(&oni_settings::PipelineSettings) -> oni_settings::PipelineSettings) -> Option<gpui::Stateful<gpui::Div>> {
    shown.then(|| {
        ds::mini(id, None, Some(tr("Reset").into()), true).on_click(cx.listener(move |this, _e, _w, cx| {
            cx.stop_propagation();
            let next = rest(this.settings());
            this.editor_write(next, cx);
        }))
    })
}

impl Studio {
    pub fn curves_block(&self, cx: &Context<Self>) -> AnyElement {
        let s = self.settings();
        let (marked, tab_on) = (curves::marked(s), self.editors.curve_tab);
        let tabs = curves::NAMES.iter().enumerate().map(|(i, name)| {
            let t = tab(format!("curves-{name}"), name, i == tab_on, marked[i]);
            t.on_click(cx.listener(move |this, _e, _w, cx| {
                this.editors.curve_tab = i;
                cx.notify();
            }))
        });
        let (plot_size, channel) = (square(), curves::CHANNELS[tab_on]);
        let mut strokes = plot::quarters(plot_size.w, plot_size.h, c(QUARTER));
        strokes.push(Stroke::new(vec![(0.0, plot_size.h), (plot_size.w, 0.0)], c(theme::SEPARATOR), 1.0));
        strokes.push(Stroke::new(curves::trace(s, tab_on, plot_size, STEPS), tint(channel), 2.0));
        let dot = |p| Disc { at: curves::screen(p, plot_size), size: DOT, fill: tint(channel), edge: None };
        let discs = curves::curve(s, tab_on).points.iter().copied().map(dot).collect();
        let plot = div().relative().w(px(SIDE)).h(px(SIDE)).rounded(theme::radius_card()).overflow_hidden().cursor_crosshair();
        let plot = plot.child(self.editors.curve_plot.clone()).child(plot::overlay(strokes, discs)).child(geom::probe("plot:curves"));
        let plot = plot.on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _w, cx| this.curve_press(e, cx)));
        let body = div().flex().flex_col().gap(px(theme::SPACE_SM)).child(ds::segmented().children(tabs)).child(plot);
        let reset = reset("reset-curves", marked.contains(&true), cx, curves::rest);
        self.own_block(CURVES, reset, body, cx)
    }

    /// A press on the curve: a double click removes the point under it, a press takes the point within reach or adds one.
    fn curve_press(&mut self, e: &MouseDownEvent, cx: &mut Context<Self>) {
        let Some(at) = local("plot:curves", e.position) else { return };
        let tab = self.editors.curve_tab;
        if e.click_count >= 2 {
            if let Some(next) = curves::removed(self.settings(), tab, at, square()) {
                self.editor_write(next, cx);
            }
            return;
        }
        let (next, index) = curves::pressed(self.settings(), tab, at, square());
        let Some(index) = index else { return };
        self.editor_hold(Held::Curve(index), cx);
        self.editor_write(next, cx);
    }

    pub fn saturation_block(&self, cx: &Context<Self>) -> AnyElement {
        let s = self.settings();
        let plot_size = band_plot();
        let held = match self.editors.held {
            Some(Held::Saturation(i)) => Some(i),
            _ => None,
        };
        let mut strokes = plot::quarters(plot_size.w, plot_size.h, c(QUARTER));
        strokes.push(Stroke::new(vec![(0.0, plot_size.h / 2.0), (plot_size.w, plot_size.h / 2.0)], c(theme::SEPARATOR), 1.0));
        strokes.push(Stroke::new(curves::saturation_trace(s, plot_size, 256), c(theme::SELECTED), 2.0));
        let discs = s.saturation.points.iter().enumerate().map(|(i, p)| {
            let edge = if held == Some(i) { theme::SELECTED } else { IDLE };
            Disc { at: curves::saturation_screen(*p, plot_size), size: HANDLE, fill: c(theme::CANVAS), edge: Some((c(edge), 2.0)) }
        });
        let caption = |words: &'static str| div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_TERTIARY)).child(tr(words));
        let ends = div().flex().justify_between().child(caption("Black point")).child(caption("White point"));
        let sides = div().absolute().top(px(theme::SPACE_XS)).bottom(px(theme::SPACE_XS)).left(px(theme::SPACE_SM)).flex().flex_col().justify_between();
        let sides = sides.child(caption("Saturated")).child(caption("Desaturated"));
        let plot = div().relative().w(px(SIDE)).h(px(BAND_HEIGHT)).rounded(theme::radius_card()).overflow_hidden().cursor_crosshair();
        let plot = plot.child(self.editors.saturation_plot.clone()).child(sides).child(plot::overlay(strokes, discs.collect())).child(geom::probe("plot:saturation"));
        let plot = plot.on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _w, cx| this.saturation_press(e, cx)));
        let body = div().flex().flex_col().gap(px(theme::SPACE_XS)).child(ends).child(plot);
        let reset = reset("reset-saturation", !s.saturation.is_neutral(), cx, curves::saturation_rest);
        self.own_block(SATURATION, reset, body, cx)
    }

    /// A press lays its point at the pointer at once; a double click lays it neutral, from before its first press.
    fn saturation_press(&mut self, e: &MouseDownEvent, cx: &mut Context<Self>) {
        let Some(at) = local("plot:saturation", e.position) else { return };
        if e.click_count >= 2 {
            let before = self.editors.before.clone().unwrap_or_else(|| self.settings().saturation.clone());
            if let Some(next) = curves::saturation_rested(self.settings(), &before, at, band_plot()) {
                self.editor_write(next, cx);
            }
            return;
        }
        self.editors.before = Some(self.settings().saturation.clone());
        let (next, index) = curves::saturation_pressed(self.settings(), at, band_plot());
        self.editor_hold(Held::Saturation(index), cx);
        self.editor_write(next, cx);
    }
}
