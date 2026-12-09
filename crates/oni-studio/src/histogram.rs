//! The histogram over the panel: the render's own count, read on the GPU as it lands and traced as the app traces it.

use crate::theme::{self, c};
use gpui::{Context, IntoElement, ParentElement, Render, RenderImage, Styled, Window, div, img, px};
use oni_engine::histogram::{PlotSize, Tracer, straighten};
use oni_measure::histogram::Histogram;
use std::sync::Arc;

/// The plot's height in points; its width is the panel's less its margins.
pub const HEIGHT: f32 = 96.0;

#[derive(Default)]
pub struct HistogramView {
    counted: Option<Histogram>,
    traced: Option<(f32, Arc<RenderImage>)>,
    tracer: Tracer,
}

impl HistogramView {
    pub fn counted(&mut self, h: Histogram, cx: &mut Context<Self>) {
        self.counted = Some(h);
        self.traced = None;
        cx.notify();
    }
}

impl Render for HistogramView {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let width = theme::PANEL_WIDTH - 2.0 * theme::SPACE_SM;
        let scale = window.scale_factor();
        if self.traced.as_ref().is_none_or(|(s, _)| *s != scale)
            && let Some(h) = &self.counted
        {
            let size = PlotSize::of(width, HEIGHT, scale);
            let mut bytes = self.tracer.raster(h, None, size).to_vec();
            straighten(&mut bytes);
            for p in bytes.chunks_exact_mut(4) {
                p.swap(0, 2);
            }
            let plot = image::RgbaImage::from_raw(size.width as u32, size.height as u32, bytes).map(|b| Arc::new(RenderImage::new(vec![image::Frame::new(b)])));
            self.traced = plot.map(|p| (scale, p));
        }
        let glass = div().mx(px(theme::SPACE_SM)).h(px(HEIGHT)).rounded(theme::radius_card()).bg(c(theme::CANVAS)).overflow_hidden();
        match &self.traced {
            Some((_, plot)) => glass.child(img(plot.clone()).w(px(width)).h(px(HEIGHT))),
            None => glass,
        }
    }
}
