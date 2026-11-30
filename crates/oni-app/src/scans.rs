//! A frame not yet converted shows the scan as the file holds it, a RAW's own
//! preview turned upright, never the pipeline's render: about 10 ms against a decode's 400.

use crate::display::{Params, Screen};
use crate::render;
use crate::thumbnails::{SIDE, jpeg};
use std::path::Path;

/// The settings differ from the frame taken back to unconverted, or its
/// framing was touched, which the scan's own preview would drop (beyond Swift).
pub fn is_converted(settings: &oni_settings::PipelineSettings) -> bool {
    !settings.geometry.is_neutral() || *settings != oni_core::parameters::unconverted(settings)
}

/// The tile's JPEG of the file as it holds itself; `None` for a RAW carrying no preview it reads.
pub fn scan(path: &Path) -> Option<Vec<u8>> {
    if oni_decode::decodes_via_mosaic(path) {
        let e = oni_decode::embedded::embedded(path)?;
        let (rgb, w, h) = match e.preview {
            oni_decode::embedded::Preview::Jpeg(bytes) => rgb_of(&bytes, SIDE)?,
            oni_decode::embedded::Preview::Rgb { width, height, pixels } => (pixels, width, height),
        };
        let (rgb, w, h) = oni_decode::embedded::turned(&rgb, (w, h), e.flip);
        let (rgba, w, h) = reduced(&rgb, w, h, SIDE);
        return jpeg(&rgba, w, h);
    }
    let d = render::decode_alone(path, Some(SIDE as f64)).ok()?;
    let l = d.linear;
    let rgba = render::encoded(&l, &Params::new(Screen::Srgb, l.width as u32, l.height as u32, 0), 1);
    jpeg(&rgba, l.width, l.height)
}

/// A RAW's own preview framed as its photo is (`geometry`, on a frame `full_width` pixels wide), as RGBA on `screen`'s
/// primaries no longer than `side`: what the canvas shows while ONI decodes the photo. `None` for a file carrying none.
pub fn stand_in(path: &Path, side: usize, screen: Screen, geometry: &oni_settings::frame::Geometry, full_width: f64) -> Option<(Vec<u8>, usize, usize)> {
    let e = oni_decode::embedded::embedded(path)?;
    let (rgb, w, h) = match e.preview {
        oni_decode::embedded::Preview::Jpeg(bytes) => rgb_of(&bytes, side)?,
        oni_decode::embedded::Preview::Rgb { width, height, pixels } => (pixels, width, height),
    };
    let (rgb, w, h) = oni_decode::embedded::turned(&rgb, (w, h), e.flip);
    let rgba: Vec<u8> = rgb.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect();
    // A photo framed as its file holds it reads the JPEG as decoded, the canvas scaling it.
    let (rgba, w, h) = if geometry.is_neutral() { (rgba, w, h) } else { framed(&rgba, (w, h), geometry, full_width, side) };
    Some((crate::thumbnails::to_screen(rgba, screen), w, h))
}

/// `rgba`, the whole frame `w` by `h` read at `w / full_width` of its pixels, laid as stage 0 lays the photo: turned,
/// mirrored, rotated by its angle and cropped, read bilinearly, no longer than `side`; past the frame is transparent.
pub fn framed(rgba: &[u8], (w, h): (usize, usize), g: &oni_settings::frame::Geometry, full_width: f64, side: usize) -> (Vec<u8>, usize, usize) {
    let input = oni_graph::Rect::new(0, 0, w as u32, h as u32);
    let scale = w as f64 / full_width;
    let e = oni_pipeline::geometry::extent(g, input, scale);
    // Points of what stage 0 leaves onto the full-resolution grid, then onto this copy's.
    let m = oni_pipeline::geometry::scan_from(g, input, scale).map(|r| r.map(|v| v * scale));
    let k = (side as f64 / f64::from(e.w.max(e.h).max(1))).min(1.0);
    let (ow, oh) = (((f64::from(e.w) * k).round() as usize).max(1), ((f64::from(e.h) * k).round() as usize).max(1));
    let read = |x: i64, y: i64, c: usize| -> f64 {
        if x < 0 || y < 0 || x >= w as i64 || y >= h as i64 { 0.0 } else { f64::from(rgba[(y as usize * w + x as usize) * 4 + c]) }
    };
    let mut out = vec![0u8; ow * oh * 4];
    for oy in 0..oh {
        for ox in 0..ow {
            let p = [f64::from(e.x) + (ox as f64 + 0.5) / k, f64::from(e.y) + (oy as f64 + 0.5) / k];
            let at = [m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] - 0.5, m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] - 0.5];
            let (fx, fy) = (at[0].floor(), at[1].floor());
            let (tx, ty, x, y) = (at[0] - fx, at[1] - fy, fx as i64, fy as i64);
            for c in 0..4 {
                let top = read(x, y, c) * (1.0 - tx) + read(x + 1, y, c) * tx;
                let bottom = read(x, y + 1, c) * (1.0 - tx) + read(x + 1, y + 1, c) * tx;
                out[(oy * ow + ox) * 4 + c] = (top * (1.0 - ty) + bottom * ty).round() as u8;
            }
        }
    }
    (out, ow, oh)
}

/// A JPEG's pixels as RGB rows, grey widened, decoded no smaller than `side` needs: a camera's full-size preview read
/// at an eighth costs a tenth of its whole decode.
fn rgb_of(bytes: &[u8], side: usize) -> Option<(Vec<u8>, usize, usize)> {
    let mut decoder = jpeg_decoder::Decoder::new(bytes);
    let side = u16::try_from(side.min(usize::from(u16::MAX))).ok()?;
    decoder.scale(side, side).ok()?;
    let pixels = decoder.decode().ok()?;
    let info = decoder.info()?;
    let (w, h) = (usize::from(info.width), usize::from(info.height));
    let rgb = match info.pixel_format {
        jpeg_decoder::PixelFormat::RGB24 => pixels,
        jpeg_decoder::PixelFormat::L8 => pixels.iter().flat_map(|&v| [v, v, v]).collect(),
        _ => return None,
    };
    Some((rgb, w, h))
}

/// RGB rows averaged down to `side` on the long side, opaque; a smaller image kept at its size.
fn reduced(rgb: &[u8], w: usize, h: usize, side: usize) -> (Vec<u8>, usize, usize) {
    let scale = (side as f64 / w.max(h).max(1) as f64).min(1.0);
    let (ow, oh) = (((w as f64 * scale).round() as usize).max(1), ((h as f64 * scale).round() as usize).max(1));
    let mut out = Vec::with_capacity(ow * oh * 4);
    for oy in 0..oh {
        let (y0, y1) = (oy * h / oh, ((oy + 1) * h / oh).max(oy * h / oh + 1));
        for ox in 0..ow {
            let (x0, x1) = (ox * w / ow, ((ox + 1) * w / ow).max(ox * w / ow + 1));
            let mut sum = [0u32; 3];
            for y in y0..y1 {
                for x in x0..x1 {
                    let p = (y * w + x) * 3;
                    for c in 0..3 {
                        sum[c] += u32::from(rgb[p + c]);
                    }
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            out.extend(sum.map(|v| ((v + n / 2) / n) as u8));
            out.push(255);
        }
    }
    (out, ow, oh)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 4 by 2 image of two flat halves reduced to 2 by 1: each output pixel is its half's mean.
    #[test]
    fn a_preview_is_averaged_down_to_the_tile_side() {
        let rgb: Vec<u8> = (0..8).flat_map(|i| if i % 4 < 2 { [10, 20, 30] } else { [200, 100, 50] }).collect();
        let (out, w, h) = reduced(&rgb, 4, 2, 2);
        assert_eq!((w, h), (2, 1));
        assert_eq!(out, [10, 20, 30, 255, 200, 100, 50, 255]);
        // Twin: an image already under the side keeps its size.
        assert_eq!(reduced(&rgb, 4, 2, 320).1, 4);
    }

    /// Fresh settings read as unconverted; a frame inverted as a negative reads as converted.
    #[test]
    fn a_frame_is_converted_once_its_settings_leave_the_unconverted_rest() {
        let rest = oni_core::parameters::unconverted(&oni_settings::PipelineSettings::default());
        assert!(!is_converted(&rest));
        let mut moved = rest.clone();
        moved.print.exposure += 0.5;
        assert!(is_converted(&moved), "twin: an edit converts it");
    }

    /// A frame measured on its roll shows the render and reset its scan
    /// again; a crop alone shows the render, which the scan's preview would show uncropped (owner's call).
    #[test]
    fn a_measured_frame_shows_the_render_and_a_crop_alone_its_framing() {
        use oni_settings::frame::RollReference;
        let mut measured = oni_settings::PipelineSettings::rest(oni_settings::ConversionMode::Negative, true);
        let id = oni_settings::id::Id::new();
        measured.roll_reference = Some(RollReference { id, stops: [0.4, 0.0, -0.3], black: [0.12, 0.14, 0.18], white: [0.61, 0.66, 0.7], base: None, median: None, awaiting_base: false });
        assert!(is_converted(&measured));
        let mut framed = oni_core::parameters::unconverted(&measured);
        assert!(!is_converted(&framed), "reset to default it shows its scan again");
        framed.geometry.crop = oni_settings::cg::Rect { x: 0.1, y: 0.1, width: 0.8, height: 0.8 };
        assert!(is_converted(&framed), "a cropped frame shows its crop");
        // Twin: a look moved converts it, framed or not.
        let mut looked = oni_core::parameters::unconverted(&measured);
        looked.print.exposure += 0.5;
        assert!(is_converted(&looked));
    }

    /// A file carrying no preview is read and reduced to the tile's side; one that is no image gives none.
    #[test]
    fn a_file_without_a_preview_is_reduced_to_the_tile_and_a_non_image_gives_none() {
        let dir = std::env::temp_dir().join(format!("oni-app-scans-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("scan.tif");
        image::RgbImage::from_pixel(1200, 600, image::Rgb([230, 128, 51])).save(&file).unwrap();
        let tile = scan(&file).and_then(|j| image::load_from_memory(&j).ok()).map(|i| (i.width() as usize, i.height() as usize));
        assert_eq!(tile, Some((SIDE, SIDE / 2)));
        // Twin: a file that is no image gives none.
        let text = dir.join("notes.tif");
        std::fs::write(&text, b"not an image").unwrap();
        assert!(scan(&text).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod framed_tests {
    use super::*;
    use oni_settings::frame::Geometry;

    /// A 4 by 2 frame whose red names each pixel by its place.
    fn named() -> Vec<u8> {
        (0..8u8).flat_map(|i| [i * 30, 0, 0, 255]).collect()
    }

    #[test]
    fn the_stand_in_is_framed_as_stage_0_frames_the_photo() {
        let red = |px: &[u8], w: usize, x: usize, y: usize| px[(y * w + x) * 4];
        let (same, w, h) = framed(&named(), (4, 2), &Geometry::default(), 4.0, 100);
        assert_eq!((same.clone(), w, h), (named(), 4, 2), "twin: a frame left as it is reads as the JPEG");
        let turned = Geometry { quarter_turns: 1, ..Geometry::default() };
        let (px, w, h) = framed(&named(), (4, 2), &turned, 4.0, 100);
        assert_eq!((w, h), (2, 4), "a quarter turn stands the frame up");
        let corners = [red(&px, w, 0, 0), red(&px, w, 1, 0), red(&px, w, 0, 3), red(&px, w, 1, 3)];
        let source = [0, 30, 60, 90, 120, 150, 180, 210];
        assert!(corners.iter().all(|c| source.contains(c)), "every pixel one of the frame's own: {corners:?}");
        assert_ne!(corners, [0, 30, 120, 150], "and turned, not the frame's own corners read in place");
        let cropped = Geometry { crop: oni_settings::cg::Rect { x: 0.5, y: 0.0, width: 0.5, height: 1.0 }, ..Geometry::default() };
        let (px, w, h) = framed(&named(), (4, 2), &cropped, 4.0, 100);
        assert_eq!((w, h), (2, 2), "the crop keeps its half");
        assert_eq!([red(&px, w, 0, 0), red(&px, w, 1, 0)], [60, 90], "the right half, on a bottom-left origin read y down");
    }
}
