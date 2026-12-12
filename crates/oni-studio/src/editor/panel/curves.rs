//! Curves and Saturation Curve: a channel's tabs over a square plot, and the light's two ends
//! named over an equaliser of five points; both over the output's histogram, every point taken by the hand.

use crate::editor::panel::plots::{BAND_HEIGHT, Held, SIDE, band_plot, local, square};
use crate::ds::plot::{self, Disc, Stroke};
use crate::studio::Studio;
use crate::ds::theme::{self, c, px};
use crate::ds;
use crate::ds::geom;
use crate::editor::histogram::screen;
use gpui::{AnyElement, Context, Hsla, MouseButton, MouseDownEvent, div, prelude::*};
use oni_i18n::tr;
use oni_params::curves;
use oni_settings::levels::LevelsChannel;

/// Samples of a drawn spline.
const STEPS: usize = 128;
/// A curve's point and a saturation point, in points across.
const DOT: f32 = 8.0;
const HANDLE: f32 = 10.0;

fn tint(channel: LevelsChannel) -> Hsla {
    c(match channel {
        LevelsChannel::Red => theme::CHANNEL_RED,
        LevelsChannel::Green => theme::CHANNEL_GREEN,
        LevelsChannel::Blue => theme::CHANNEL_BLUE,
        _ => theme::TEXT,
    })
}

/// The tabs of a row, the hand's dot over each one whose own value stands off its rest.
fn tab(id: String, label: &'static str, on: bool, marked: bool) -> gpui::Stateful<gpui::Div> {
    let dot = div().absolute().top(px(theme::SPACE_XS)).right(px(theme::SPACE_SM)).size(px(theme::SPACE_XS)).rounded_full().bg(c(theme::ACCENT));
    ds::segment(id, tr(label), on).flex_1().when(marked, |d| d.child(dot))
}

/// A Reset over a block while it stands off its rest.
impl Studio {
    pub fn curves_body(&self, cx: &Context<Self>) -> AnyElement {
        let s = self.settings();
        let (marked, tab_on) = (curves::marked(s), self.editor.panel.plots.curve_tab);
        let tabs = curves::NAMES.iter().enumerate().map(|(i, name)| {
            let t = tab(format!("curves-{name}"), name, i == tab_on, marked[i]);
            t.on_click(cx.listener(move |this, _e, _w, cx| {
                this.editor.panel.plots.curve_tab = i;
                cx.notify();
            }))
        });
        let (plot_size, channel) = (square(), curves::CHANNELS[tab_on]);
        let mut strokes = vec![Stroke::new(vec![(0.0, plot_size.h), (plot_size.w, 0.0)], c(theme::SEPARATOR), 1.0)];
        strokes.push(Stroke::new(curves::trace(s, tab_on, plot_size, STEPS), tint(channel), 2.0));
        let dot = |p| Disc { at: curves::screen(p, plot_size), size: DOT, fill: tint(channel), edge: None };
        let discs = curves::curve(s, tab_on).points.iter().copied().map(dot).collect();
        let over = [self.editor.panel.plots.curve_plot.clone().into_any_element(), plot::overlay(strokes, discs).into_any_element()];
        let plot = screen(SIDE, SIDE, true, over).cursor_crosshair().child(geom::probe("plot:curves"));
        let plot = plot.on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _w, cx| this.curve_press(e, cx)));
        let pick = |this: &mut Studio, i: usize, _w: &mut gpui::Window, cx: &mut Context<Studio>| {
            this.editor.panel.plots.curve_tab = i;
            cx.notify();
        };
        let tabs = self.keyed(ds::segmented().children(tabs), "curves-tabs", vec![true; curves::NAMES.len()], Some(tab_on), pick, cx);
        div().flex().flex_col().gap(px(theme::SPACE_SM)).child(tabs).child(plot).into_any_element()
    }

    /// A press on the curve: a double click removes the point under it, a press takes the point within reach or adds one.
    fn curve_press(&mut self, e: &MouseDownEvent, cx: &mut Context<Self>) {
        let Some(at) = local("plot:curves", e.position) else { return };
        let tab = self.editor.panel.plots.curve_tab;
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

    pub fn saturation_body(&self, cx: &Context<Self>) -> AnyElement {
        let s = self.settings();
        let plot_size = band_plot();
        let held = match self.editor.panel.plots.held {
            Some(Held::Saturation(i)) => Some(i),
            _ => None,
        };
        let mut strokes = vec![Stroke::new(vec![(0.0, plot_size.h / 2.0), (plot_size.w, plot_size.h / 2.0)], c(theme::SEPARATOR), 1.0)];
        strokes.push(Stroke::new(curves::saturation_trace(s, plot_size, 256), c(theme::SELECTED), 2.0));
        let discs = s.saturation.points.iter().enumerate().map(|(i, p)| {
            let edge = if held == Some(i) { theme::SELECTED } else { theme::TEXT_SECONDARY };
            Disc { at: curves::saturation_screen(*p, plot_size), size: HANDLE, fill: c(theme::CANVAS), edge: Some((c(edge), 2.0)) }
        });
        let caption = |words: &'static str| div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_TERTIARY)).child(tr(words));
        let ends = div().flex().justify_between().child(caption("Black point")).child(caption("White point"));
        let sides = div().absolute().top(px(theme::SPACE_XS)).bottom(px(theme::SPACE_XS)).left(px(theme::SPACE_SM)).flex().flex_col().justify_between();
        let sides = sides.child(caption(oni_i18n::marked("Saturated"))).child(caption(oni_i18n::marked("Desaturated")));
        let over = [self.editor.panel.plots.saturation_plot.clone().into_any_element(), sides.into_any_element(), plot::overlay(strokes, discs.collect()).into_any_element()];
        let plot = screen(SIDE, BAND_HEIGHT, true, over).cursor_crosshair().child(geom::probe("plot:saturation"));
        let plot = plot.on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _w, cx| this.saturation_press(e, cx)));
        div().flex().flex_col().gap(px(theme::SPACE_XS)).child(ends).child(plot).into_any_element()
    }

    /// A press lays its point at the pointer at once; a double click lays it neutral, from before its first press.
    fn saturation_press(&mut self, e: &MouseDownEvent, cx: &mut Context<Self>) {
        let Some(at) = local("plot:saturation", e.position) else { return };
        if e.click_count >= 2 {
            let before = self.editor.panel.plots.before.clone().unwrap_or_else(|| self.settings().saturation.clone());
            if let Some(next) = curves::saturation_rested(self.settings(), &before, at, band_plot()) {
                self.editor_write(next, cx);
            }
            return;
        }
        self.editor.panel.plots.before = Some(self.settings().saturation.clone());
        let (next, index) = curves::saturation_pressed(self.settings(), at, band_plot());
        self.editor_hold(Held::Saturation(index), cx);
        self.editor_write(next, cx);
    }
}
