//! A histogram plot: the render's own count over the panel, read on the GPU as it lands, or a stage's input under its
//! block, one channel in focus; traced off the interface thread. An editor lays it in a recessed screen.

use crate::ds::plot;
use crate::ds::theme::{self, c, px};
use gpui::{BoxShadow, Context, Div, IntoElement, ParentElement, Render, RenderImage, Styled, Window, div, img, point, prelude::FluentBuilder};
use oni_engine::histogram::{PlotSize, Tracer, straighten};
use oni_measure::histogram::Histogram;
use std::sync::{Arc, Mutex};

/// The panel's plot's height in points; its width is the panel's.
pub const HEIGHT: f32 = 150.0;

pub struct HistogramView {
    counted: Option<Histogram>,
    traced: Option<Arc<RenderImage>>,
    tracer: Arc<Mutex<Tracer>>,
    size: (f32, f32),
    focus: Option<usize>,
    /// The window's scale, read at each render, which the plot is traced at.
    scale: f32,
    /// Its own glass under it, or none where an editor's screen lays one.
    glass: bool,
    /// Whether it was traced for the light appearance's ground, where its luminance is drawn black.
    light: bool,
    /// One trace at most runs; `stale` asks one more once it lands.
    tracing: bool,
    stale: bool,
}

impl HistogramView {
    /// A plot of `width` by `height` points, every channel alike.
    pub fn new(width: f32, height: f32) -> HistogramView {
        let tracer = Arc::new(Mutex::new(Tracer::default()));
        HistogramView { counted: None, traced: None, tracer, size: (width, height), focus: None, scale: 2.0, tracing: false, stale: false, glass: true, light: false }
    }

    /// A plot for an editor's screen, whose glass and quarter lines lie under it.
    pub fn on_screen(width: f32, height: f32) -> HistogramView {
        HistogramView { glass: false, ..HistogramView::new(width, height) }
    }

    pub fn counted(&mut self, h: Histogram, cx: &mut Context<Self>) {
        self.counted = Some(h);
        self.retrace(cx);
    }

    /// What the count it draws counted on the red channel, which a check reads.
    pub fn total(&self) -> Option<f32> {
        self.counted.as_ref().map(|h| h.rgb.iter().map(|b| b[0]).sum())
    }

    /// The channel drawn in front, the others behind it; none draws them alike.
    pub fn focus(&mut self, focus: Option<usize>, cx: &mut Context<Self>) {
        if self.focus != focus {
            self.focus = focus;
            self.retrace(cx);
        }
    }

    /// The plot traced again on a background thread, the one shown kept until it lands, then let go of in the atlas:
    /// a 2x trace takes about 3 ms, a frame's whole budget at 120 Hz.
    fn retrace(&mut self, cx: &mut Context<Self>) {
        self.stale = true;
        if self.tracing {
            return;
        }
        let Some(h) = self.counted.clone() else { return };
        (self.tracing, self.stale) = (true, false);
        let (tracer, focus, size) = (self.tracer.clone(), self.focus, PlotSize::of(self.size.0, self.size.1, self.scale).on_light(self.light));
        let traced = cx.background_executor().spawn(async move { trace(&mut tracer.lock().expect("tracer"), &h, focus, size) });
        cx.spawn(async move |view, cx| {
            let plot = traced.await;
            let _ = view.update(cx, |v, cx| {
                v.tracing = false;
                if let Some(old) = std::mem::replace(&mut v.traced, plot) {
                    cx.drop_image(old, None);
                }
                cx.notify();
                if v.stale {
                    v.retrace(cx);
                }
            });
        })
        .detach();
    }
}

/// An editor's screen `w` by `h` recessed in the panel: its quarter lines engraved on its glass where `grid`, then
/// `over` (its histogram, its drawing), the hollow's shade under its rim and its dark edge, its lower lip lit.
pub fn screen(w: f32, h: f32, grid: bool, over: impl IntoIterator<Item = gpui::AnyElement>) -> Div {
    screen_on(theme::READOUT, w, h, grid, over)
}

/// `screen` on `glass`: an instrument's own, dark in both appearances, where its inks stay light.
pub fn screen_on(glass: theme::Colour, w: f32, h: f32, grid: bool, over: impl IntoIterator<Item = gpui::AnyElement>) -> Div {
    let lip = BoxShadow { color: c(theme::WELL_LIP.0), offset: point(px(0.0), px(1.0)), blur_radius: px(0.0), spread_radius: px(0.0), inset: false };
    let shade = BoxShadow { color: c(theme::TABS_SHADE), offset: point(px(0.0), px(theme::TABS_DROP)), blur_radius: px(theme::TABS_REACH), spread_radius: px(0.0), inset: true };
    let hollow = div().absolute().inset_0().rounded(theme::radius_track()).border_1().border_color(c(theme::WELL_EDGE)).shadow(vec![shade]);
    let quarters = grid.then(|| plot::overlay(plot::quarters(f64::from(w), f64::from(h), c(theme::PLOT_GRID)), Vec::new()));
    let glass = div().absolute().inset_0().rounded(theme::radius_track()).overflow_hidden().bg(c(glass)).children(quarters).children(over).child(hollow);
    div().relative().w(px(w)).h(px(h)).flex_none().rounded(theme::radius_track()).shadow(vec![lip]).child(glass)
}

/// The plot as GPUI's image: straight alpha, BGRA.
fn trace(tracer: &mut Tracer, h: &Histogram, focus: Option<usize>, size: PlotSize) -> Option<Arc<RenderImage>> {
    let mut bytes = tracer.raster(h, focus, size).to_vec();
    straighten(&mut bytes);
    for p in bytes.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    image::RgbaImage::from_raw(size.width as u32, size.height as u32, bytes).map(|b| Arc::new(RenderImage::new(vec![image::Frame::new(b)])))
}

impl Render for HistogramView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (width, height) = self.size;
        let light = theme::pick((false, true));
        if window.scale_factor() != self.scale || light != self.light {
            (self.scale, self.light) = (window.scale_factor(), light);
            self.retrace(cx);
        }
        let glass = div().w(px(width)).h(px(height)).flex_none().when(self.glass, |d| d.bg(c(theme::READOUT))).overflow_hidden();
        match &self.traced {
            Some(plot) => glass.child(img(plot.clone()).w(px(width)).h(px(height))),
            None => glass,
        }
    }
}
