//! A stock's canister, its SVG in its own colours, read once from the stocks' files, and drawn once at each size the
//! screen's own pixels ask, so its lines stay sharp at any size.

use crate::ds::theme::px;
use gpui::{App, Bounds, Corners, DevicePixels, Image, ImageFormat, IntoElement, Pixels, RenderImage, Size, Styled, SvgRenderer, SvgSize, Window, canvas};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

thread_local! {
    static DRAWN: RefCell<HashMap<&'static str, Option<Arc<Image>>>> = RefCell::default();
    static SHARP: RefCell<HashMap<(&'static str, u32), Option<Arc<RenderImage>>>> = RefCell::default();
}

/// The canister of the stock `id`, its type's generic one where it draws none of its own.
pub fn of(id: &'static str) -> Option<Arc<Image>> {
    DRAWN.with(|d| d.borrow_mut().entry(id).or_insert_with(|| art(id).map(|bytes| Arc::new(Image::from_bytes(ImageFormat::Svg, bytes)))).clone())
}

/// The canister of the stock `id` in a square `side` points wide, centred in it as its artwork is; nothing for a stock
/// the catalogue lacks.
pub fn icon(id: &'static str, side: f32) -> impl IntoElement {
    let paint = move |bounds: Bounds<Pixels>, (), window: &mut Window, cx: &mut App| {
        let pixels = (side * window.scale_factor()).round() as u32;
        if let Some(image) = sharp(id, pixels, cx) {
            let _ = window.paint_image(bounds, bounds, Corners::default(), image, 0, false);
        }
    };
    canvas(|_, _, _| (), paint).size(px(side)).flex_none()
}

/// The canister of `id` drawn `pixels` square, once for every row that shows it.
fn sharp(id: &'static str, pixels: u32, cx: &App) -> Option<Arc<RenderImage>> {
    SHARP.with(|s| s.borrow_mut().entry((id, pixels)).or_insert_with(|| raster(&cx.svg_renderer(), &art(id)?, pixels)).clone())
}

/// `svg` drawn on a square of `pixels`, the screen's own, so no resampling softens its lines.
fn raster(renderer: &SvgRenderer, svg: &[u8], pixels: u32) -> Option<Arc<RenderImage>> {
    let side = Size { width: DevicePixels(pixels as i32), height: DevicePixels(pixels as i32) };
    renderer.render_parsed(&renderer.parse_svg(svg).ok()?, SvgSize::ExactSize(side)).ok()
}

fn art(id: &str) -> Option<Vec<u8>> {
    let catalogue = oni_settings::stocks::current();
    let kind = catalogue.film(id)?;
    let own = kind.canister.and_then(|svg| catalogue.canister(svg));
    let generic = || catalogue.film(kind.kind.generic()).and_then(|g| g.canister).and_then(|svg| catalogue.canister(svg));
    Some(own.or_else(generic)?.bytes.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ds::theme;

    /// The first and last columns of `image` holding any ink.
    fn inked(image: &RenderImage) -> (usize, usize) {
        let (width, bytes) = (image.size(0).width.0 as usize, image.as_bytes(0).expect("a frame"));
        let columns: Vec<usize> = bytes.chunks_exact(4).enumerate().filter(|(_, p)| p[3] > 0).map(|(i, _)| i % width).collect();
        (*columns.iter().min().expect("ink"), *columns.iter().max().expect("ink"))
    }

    #[test]
    fn a_canister_is_drawn_on_its_slot_s_own_pixels_centred_as_its_artwork() {
        let (svg, art) = (SvgRenderer::new(Arc::new(())), art("kodak-portra800").expect("Portra 800's canister"));
        let pixels = (theme::STOCK_SLOT * 2.0) as u32;
        let drawn = raster(&svg, &art, pixels).expect("drawn");
        assert_eq!((drawn.size(0).width.0, drawn.size(0).height.0), (pixels as i32, pixels as i32));
        // The artwork lies on 12 to 36 of its 48 points: as many pixels free either side.
        let (left, right) = inked(&drawn);
        assert!((left as i32 - (pixels as i32 - 1 - right as i32)).abs() <= 1, "{left}..{right} of {pixels}");
        // Twin: drawn at its own size, as an image element draws an SVG, it lands on other pixels than the slot's.
        let own = svg.render_parsed(&svg.parse_svg(&art).expect("parsed"), SvgSize::ScaleFactor(1.0)).expect("drawn");
        assert_ne!(own.size(0).width.0, pixels as i32);
    }
}
