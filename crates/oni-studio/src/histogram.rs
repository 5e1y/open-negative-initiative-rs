//! A histogram plot: the render's own count over the panel, read on the GPU as it lands, or a stage's input under its
//! block, one channel in focus; traced as the app traces it, off the interface thread.

use crate::theme;
use gpui::{Context, IntoElement, ParentElement, Render, RenderImage, Styled, Window, div, img};
use crate::theme::px;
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
    /// One trace at most runs; `stale` asks one more once it lands.
    tracing: bool,
    stale: bool,
}

impl HistogramView {
    /// A plot of `width` by `height` points, every channel alike.
    pub fn new(width: f32, height: f32) -> HistogramView {
        let tracer = Arc::new(Mutex::new(Tracer::default()));
        HistogramView { counted: None, traced: None, tracer, size: (width, height), focus: None, scale: 2.0, tracing: false, stale: false }
    }

    pub fn counted(&mut self, h: Histogram, cx: &mut Context<Self>) {
        self.counted = Some(h);
        self.retrace(cx);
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
        let (tracer, focus, size) = (self.tracer.clone(), self.focus, PlotSize::of(self.size.0, self.size.1, self.scale));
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
        if window.scale_factor() != self.scale {
            self.scale = window.scale_factor();
            self.retrace(cx);
        }
        let glass = div().w(px(width)).h(px(height)).flex_none().bg(theme::glass()).overflow_hidden();
        match &self.traced {
            Some(plot) => glass.child(img(plot.clone()).w(px(width)).h(px(height))),
            None => glass,
        }
    }
}
