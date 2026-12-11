//! The drawn parameters' plots, laid by the panel as any parameter: their state, the hand's drag across a plot or a
//! band's slider, the output's histogram under the two curves, and the scripts' hands on them.

use crate::ds::geom;
use crate::editor::histogram::HistogramView;
use crate::studio::Studio;
use crate::ds::theme;
use gpui::{AnyElement, AppContext, Context, Entity, Pixels, Point};
use oni_core::Command;
use oni_measure::histogram::Histogram;
use oni_params::{CURVES, Drawing, SATURATION, Tab};
use oni_params::curves::{self, Plot};
use oni_params::mixer::{self, Grab, Grip, Wheel};
use oni_settings::PipelineSettings;
use oni_settings::curves::SaturationCurve;
use oni_settings::spectrogram::Band;

/// The drag a plot's hand holds, read by the panel's drag.
pub const PLOT: &str = "editor-plot";
/// The band sliders' tracks, hue, saturation and luminance.
pub const TRACKS: [&str; 3] = ["mixer-hue", "mixer-saturation", "mixer-luminance"];
/// The square plots' side and the saturation's height, the panel's width less its block's margins.
pub const SIDE: f32 = theme::PANEL_WIDTH - 2.0 * theme::SPACE_MD;
pub const BAND_HEIGHT: f32 = 96.0;

/// What the hand holds: a curve's point, a saturation point, a wheel's point from where it was taken, a band's slider.
#[derive(Clone, Copy)]
pub enum Held {
    Curve(usize),
    Saturation(usize),
    Wheel(Grab, (f64, f64)),
    Band(usize),
}

pub struct EditorsState {
    pub curve_tab: usize,
    pub band: usize,
    pub held: Option<Held>,
    /// The wheel's point a hand took last, drawn lit.
    pub lit: Option<Grip>,
    /// The saturation as it stood before the last press, which a double click starts from.
    pub before: Option<SaturationCurve>,
    pub curve_plot: Entity<HistogramView>,
    pub saturation_plot: Entity<HistogramView>,
    counted: Option<Histogram>,
    generation: u64,
    fed: [u64; 2],
}

impl EditorsState {
    pub fn new<T>(cx: &mut Context<T>) -> EditorsState {
        let curve_plot = cx.new(|_| HistogramView::on_screen(SIDE, SIDE));
        let saturation_plot = cx.new(|_| HistogramView::on_screen(SIDE, BAND_HEIGHT));
        EditorsState { curve_tab: 0, band: 0, held: None, lit: None, before: None, curve_plot, saturation_plot, counted: None, generation: 0, fed: [0; 2] }
    }
}

pub fn square() -> Plot {
    Plot { w: SIDE as f64, h: SIDE as f64 }
}

pub fn band_plot() -> Plot {
    Plot { w: SIDE as f64, h: BAND_HEIGHT as f64 }
}

pub fn wheel() -> Wheel {
    Wheel { side: SIDE as f64 }
}

/// The pointer in the points of the element probed as `name`.
pub fn local(name: &str, at: Point<Pixels>) -> Option<(f64, f64)> {
    let b = geom::get(name)?;
    Some((f64::from(f32::from(at.x - b.origin.x)), f64::from(f32::from(at.y - b.origin.y))))
}

impl Studio {
    /// A drawn parameter's plot, its block laid by the panel.
    pub fn drawn(&self, drawing: Drawing, cx: &Context<Self>) -> AnyElement {
        match drawing {
            Drawing::Curves => self.curves_body(cx),
            Drawing::Wheel => self.mixer_body(cx),
            Drawing::Points => self.saturation_body(cx),
            Drawing::Window => self.levels_body(cx),
        }
    }

    fn editor_shown(&self, block: &str) -> bool {
        let shown = oni_params::all().iter().any(|p| p.block == block && (p.shown)(self.settings(), self.prefs));
        self.editing && self.editor.tab == Tab::Colour && !self.block_folded(block) && shown
    }

    /// The output's count landed with a render: kept, and laid under each curve shown.
    pub fn editors_counted(&mut self, h: Histogram, cx: &mut Context<Self>) {
        self.editor.panel.plots.counted = Some(h);
        self.editor.panel.plots.generation += 1;
        self.editors_fed(cx);
    }

    /// Each curve shown takes the count it has not traced yet: one opened since lays the last one.
    pub fn editors_fed(&mut self, cx: &mut Context<Self>) {
        let Some(h) = self.editor.panel.plots.counted.clone() else { return };
        for (i, block) in [CURVES, SATURATION].into_iter().enumerate() {
            if self.editor_shown(block) && self.editor.panel.plots.fed[i] != self.editor.panel.plots.generation {
                self.editor.panel.plots.fed[i] = self.editor.panel.plots.generation;
                let plot = if i == 0 { &self.editor.panel.plots.curve_plot } else { &self.editor.panel.plots.saturation_plot };
                plot.update(cx, |p, cx| p.counted(h.clone(), cx));
            }
        }
    }

    /// A write unless it changes nothing.
    pub fn editor_write(&mut self, next: PipelineSettings, cx: &mut Context<Self>) {
        if next != *self.settings() {
            self.command(Command::Write(Box::new(next)), cx);
        }
    }

    /// The hand taking what it pressed: one step of the history until it lets go.
    pub fn editor_hold(&mut self, held: Held, cx: &mut Context<Self>) {
        self.store.hold();
        (self.editor.panel.plots.held, self.editor.panel.drag) = (Some(held), Some(PLOT));
        cx.notify();
    }

    /// The pointer moved with an editor's point or slider held; whether it was one.
    pub fn editor_drag(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) -> bool {
        let Some(held) = self.editor.panel.plots.held else { return false };
        let s = self.settings();
        let next = match held {
            Held::Curve(i) => local("plot:curves", at).map(|p| curves::dragged(s, self.editor.panel.plots.curve_tab, i, p, square())),
            Held::Saturation(i) => local("plot:saturation", at).map(|p| curves::saturation_dragged(s, i, p, band_plot())),
            Held::Wheel(grab, from) => local("plot:wheel", at).map(|p| mixer::dragged(wheel(), grab, (p.0 - from.0, p.1 - from.1), s)),
            Held::Band(field) => geom::get(&format!("track:{}", TRACKS[field])).map(|b| {
                let along = f32::from(at.x - b.origin.x) / f32::from(b.size.width).max(1.0);
                mixer::slid(s, Band::ALL[self.editor.panel.plots.band], field, along)
            }),
        };
        if let Some(next) = next {
            self.editor_write(next, cx);
        }
        true
    }

    /// The hand off an editor, whether it held one: its moves one step of the history.
    pub fn editors_release(&mut self) -> bool {
        let held = self.editor.panel.plots.held.take().is_some();
        if held {
            self.store.release();
        }
        held
    }

    /// A script's hand on a curve: a press at `x`, `y` of tab `tab`'s plot, 0 to 1 from the bottom left.
    pub fn curve_step(&mut self, tab: usize, x: f64, y: f64, cx: &mut Context<Self>) {
        self.editor.panel.plots.curve_tab = tab.min(4);
        let at = (x * square().w, (1.0 - y) * square().h);
        let next = curves::pressed(self.settings(), self.editor.panel.plots.curve_tab, at, square()).0;
        self.editor_write(next, cx);
    }

    /// A script's hand on the saturation: point `index` raised to `y`, 0 grey to 1 doubled.
    pub fn saturation_step(&mut self, index: usize, y: f64, cx: &mut Context<Self>) {
        let s = self.settings();
        let Some(p) = s.saturation.points.get(index) else { return };
        let at = (curves::saturation_screen(*p, band_plot()).0, (1.0 - y) * band_plot().h);
        let next = curves::saturation_dragged(s, index, at, band_plot());
        self.editor_write(next, cx);
    }

    /// A script's hand on the mixer: band `band`'s `field` laid at `at` of its slider.
    pub fn mixer_step(&mut self, band: usize, field: usize, at: f32, cx: &mut Context<Self>) {
        self.editor.panel.plots.band = band.min(7);
        let next = mixer::slid(self.settings(), Band::ALL[self.editor.panel.plots.band], field.min(2), at);
        self.editor_write(next, cx);
    }
}
