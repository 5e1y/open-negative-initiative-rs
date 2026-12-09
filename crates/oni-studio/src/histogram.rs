//! A histogram plot: the render's own count over the panel, read on the GPU as it lands, or a stage's input under its
//! block, one channel in focus; traced as the app traces it.

use crate::theme;
use gpui::{Context, IntoElement, ParentElement, Render, RenderImage, Styled, Window, div, img};
use crate::theme::px;
use oni_engine::histogram::{PlotSize, Tracer, straighten};
use oni_measure::histogram::Histogram;
use std::sync::Arc;

/// The panel's plot's height in points; its width is the panel's.
pub const HEIGHT: f32 = 150.0;

pub struct HistogramView {
    counted: Option<Histogram>,
    traced: Option<(f32, Arc<RenderImage>)>,
    tracer: Tracer,
    size: (f32, f32),
    focus: Option<usize>,
}

impl HistogramView {
    /// A plot of `width` by `height` points, every channel alike.
    pub fn new(width: f32, height: f32) -> HistogramView {
        HistogramView { counted: None, traced: None, tracer: Tracer::default(), size: (width, height), focus: None }
    }

    pub fn counted(&mut self, h: Histogram, cx: &mut Context<Self>) {
        self.counted = Some(h);
        self.traced = None;
        cx.notify();
    }

    /// The channel drawn in front, the others behind it; none draws them alike.
    pub fn focus(&mut self, focus: Option<usize>, cx: &mut Context<Self>) {
        if self.focus != focus {
            (self.focus, self.traced) = (focus, None);
            cx.notify();
        }
    }
}

impl Render for HistogramView {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let (width, height) = self.size;
        let scale = window.scale_factor();
        if self.traced.as_ref().is_none_or(|(s, _)| *s != scale)
            && let Some(h) = &self.counted
        {
            let size = PlotSize::of(width, height, scale);
            let mut bytes = self.tracer.raster(h, self.focus, size).to_vec();
            straighten(&mut bytes);
            for p in bytes.chunks_exact_mut(4) {
                p.swap(0, 2);
            }
            let plot = image::RgbaImage::from_raw(size.width as u32, size.height as u32, bytes).map(|b| Arc::new(RenderImage::new(vec![image::Frame::new(b)])));
            self.traced = plot.map(|p| (scale, p));
        }
        let glass = div().w(px(width)).h(px(height)).flex_none().bg(theme::glass()).overflow_hidden();
        match &self.traced {
            Some((_, plot)) => glass.child(img(plot.clone()).w(px(width)).h(px(height))),
            None => glass,
        }
    }
}
