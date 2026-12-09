//! A frame not yet converted shows the scan as the file holds it, a RAW's own
//! preview turned upright, never the pipeline's render: about 10 ms against a decode's 400.

use crate::display::{Params, Screen};
use crate::render;
use crate::thumbnails::{SIDE, ToScreen, jpeg};
use oni_decode::embedded;
use std::path::Path;

/// The settings differ from the frame taken back to unconverted, or its
/// framing was touched, which the scan's own preview would drop (beyond Swift).
pub fn is_converted(settings: &oni_settings::PipelineSettings) -> bool {
    !settings.geometry.is_neutral() || *settings != oni_core::parameters::unconverted(settings)
}

/// The tile's JPEG of the file as it holds itself; `None` for a RAW carrying no preview it reads.
pub fn scan(path: &Path) -> Option<Vec<u8>> {
    if oni_decode::decodes_via_mosaic(path) {
        let e = embedded::embedded(path)?;
        let (rgb, w, h) = match e.preview {
            embedded::Preview::Jpeg(bytes) => rgb_of(&bytes, SIDE)?,
            embedded::Preview::Rgb { width, height, pixels } => (pixels, width, height),
        };
        let (rgb, w, h) = embedded::turned(&rgb, (w, h), e.flip);
        let (rgba, w, h) = reduced(&rgb, w, h, SIDE);
        return jpeg(&rgba, w, h);
    }
    let d = render::decode_alone(path, Some(SIDE as f64)).ok()?;
    let l = d.linear;
    let rgba = render::encoded(&l, &Params::new(Screen::Srgb, l.width as u32, l.height as u32, 0), 1);
    jpeg(&rgba, l.width, l.height)
}

/// A RAW's own preview framed as its photo is (`geometry`), as RGBA on `screen`'s primaries no longer than `side`: what
/// the canvas shows while ONI decodes the photo. `None` for a file carrying none, or framed and of a size LibRaw cannot read.
pub fn stand_in(path: &Path, side: usize, screen: Screen, geometry: &oni_settings::frame::Geometry) -> Option<(Vec<u8>, usize, usize)> {
    let e = embedded::embedded(path)?;
    let (rgb, w, h) = match e.preview {
        embedded::Preview::Jpeg(bytes) => rgb_of(&bytes, side)?,
        embedded::Preview::Rgb { width, height, pixels } => (pixels, width, height),
    };
    // A photo framed as its file holds it reads the JPEG as decoded, the canvas scaling it.
    let framing = if geometry.is_neutral() {
        None
    } else {
        Some(Framing::new(geometry, embedded::upright(e.flip, (w, h)), oni_decode::full_size(path)?.0 as f64, side))
    };
    Some(laid(&rgb, (w, h), e.flip, framing.as_ref(), &ToScreen::new(screen)))
}

/// How stage 0 lays the photo on a copy `w` by `h` of a frame `full_width` pixels wide: turned, mirrored, rotated by its
/// angle and cropped, no longer than `side`, each output pixel read bilinearly off the copy, transparent past it.
struct Framing {
    e: oni_graph::Rect,
    k: f64,
    m: [[f64; 3]; 2],
    sides: (usize, usize),
}

impl Framing {
    fn new(g: &oni_settings::frame::Geometry, (w, h): (usize, usize), full_width: f64, side: usize) -> Framing {
        let input = oni_graph::Rect::new(0, 0, w as u32, h as u32);
        let scale = w as f64 / full_width;
        let e = oni_pipeline::geometry::extent(g, input, scale);
        // Points of what stage 0 leaves onto the full-resolution grid, then onto this copy's.
        let m = oni_pipeline::geometry::scan_from(g, input, scale).map(|r| r.map(|v| v * scale));
        let k = (side as f64 / f64::from(e.w.max(e.h).max(1))).min(1.0);
        let sides = (((f64::from(e.w) * k).round() as usize).max(1), ((f64::from(e.h) * k).round() as usize).max(1));
        Framing { e, k, m, sides }
    }

    /// The output pixel at `(ox, oy)`, read off the copy through `read(x, y, channel)`.
    fn sample(&self, ox: usize, oy: usize, read: impl Fn(i64, i64, usize) -> f64) -> [u8; 4] {
        let (e, m, k) = (self.e, self.m, self.k);
        let p = [f64::from(e.x) + (ox as f64 + 0.5) / k, f64::from(e.y) + (oy as f64 + 0.5) / k];
        let at = [m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] - 0.5, m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] - 0.5];
        let (fx, fy) = (at[0].floor(), at[1].floor());
        let (tx, ty, x, y) = (at[0] - fx, at[1] - fy, fx as i64, fy as i64);
        std::array::from_fn(|c| {
            let top = read(x, y, c) * (1.0 - tx) + read(x + 1, y, c) * tx;
            let bottom = read(x, y + 1, c) * (1.0 - tx) + read(x + 1, y + 1, c) * tx;
            (top * (1.0 - ty) + bottom * ty).round() as u8
        })
    }
}

/// `rgb`, `w` by `h` as decoded, turned by `flip`, framed where `framing` says and carried to the screen as RGBA, in one
/// pass over bands of rows on every core, as an opening waits on it: a camera's 6 Mpx JPEG takes 28 ms on one core, 5 on 12.
fn laid(rgb: &[u8], (w, h): (usize, usize), flip: i32, framing: Option<&Framing>, carry: &ToScreen) -> (Vec<u8>, usize, usize) {
    let upright = embedded::upright(flip, (w, h));
    let (ow, oh) = framing.map_or(upright, |f| f.sides);
    let read = |x: i64, y: i64, c: usize| -> f64 {
        if x < 0 || y < 0 || x >= upright.0 as i64 || y >= upright.1 as i64 {
            0.0
        } else if c == 3 {
            255.0
        } else {
            f64::from(rgb[embedded::under(flip, (w, h), y as usize, x as usize) * 3 + c])
        }
    };
    let mut out = vec![0u8; ow * oh * 4];
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(oh.max(1));
    let band = oh.div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        for (i, rows) in out.chunks_mut((band * ow * 4).max(1)).enumerate() {
            let read = &read;
            scope.spawn(move || {
                for (n, row) in rows.chunks_exact_mut(ow * 4).enumerate() {
                    let oy = i * band + n;
                    for (ox, px) in row.chunks_exact_mut(4).enumerate() {
                        let p = match framing {
                            Some(f) => f.sample(ox, oy, read),
                            None => {
                                let s = embedded::under(flip, (w, h), oy, ox) * 3;
                                [rgb[s], rgb[s + 1], rgb[s + 2], 255]
                            }
                        };
                        let [r, g, b] = carry.pixel([p[0], p[1], p[2]]);
                        px.copy_from_slice(&[r, g, b, p[3]]);
                    }
                }
            });
        }
    });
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
        measured.roll_reference = Some(RollReference { id, stops: [0.4, 0.0, -0.3], black: [0.12, 0.14, 0.18], white: [0.61, 0.66, 0.7],
            base: None, median: None, awaiting_base: false, camera_channels: false });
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
        (0..8u8).flat_map(|i| [i * 30, 0, 0]).collect()
    }

    /// `named` laid as stage 0 frames it under `g`, on an sRGB screen.
    fn framed(g: &Geometry) -> (Vec<u8>, usize, usize) {
        laid(&named(), (4, 2), 0, Some(&Framing::new(g, (4, 2), 4.0, 100)), &ToScreen::new(Screen::Srgb))
    }

    #[test]
    fn the_stand_in_is_framed_as_stage_0_frames_the_photo() {
        let red = |px: &[u8], w: usize, x: usize, y: usize| px[(y * w + x) * 4];
        let opaque: Vec<u8> = named().chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect();
        assert_eq!(framed(&Geometry::default()), (opaque, 4, 2), "twin: a frame left as it is reads as the JPEG");
        let (px, w, h) = framed(&Geometry { quarter_turns: 1, ..Geometry::default() });
        assert_eq!((w, h), (2, 4), "a quarter turn stands the frame up");
        let corners = [red(&px, w, 0, 0), red(&px, w, 1, 0), red(&px, w, 0, 3), red(&px, w, 1, 3)];
        let source = [0, 30, 60, 90, 120, 150, 180, 210];
        assert!(corners.iter().all(|c| source.contains(c)), "every pixel one of the frame's own: {corners:?}");
        assert_ne!(corners, [0, 30, 120, 150], "and turned, not the frame's own corners read in place");
        let (px, w, h) = framed(&Geometry { crop: oni_settings::cg::Rect { x: 0.5, y: 0.0, width: 0.5, height: 1.0 }, ..Geometry::default() });
        assert_eq!((w, h), (2, 2), "the crop keeps its half");
        assert_eq!([red(&px, w, 0, 0), red(&px, w, 1, 0)], [60, 90], "the right half, on a bottom-left origin read y down");
    }
}

#[cfg(test)]
mod laid_tests {
    use super::*;
    use oni_settings::frame::Geometry;

    /// The stand-in as four whole passes laid it: turned, widened, framed by `(g, full_width, side)`, carried to the screen.
    fn passes(rgb: &[u8], (w, h): (usize, usize), flip: i32, framing: Option<(&Geometry, f64, usize)>, screen: Screen) -> (Vec<u8>, usize, usize) {
        let (rgb, w, h) = embedded::turned(rgb, (w, h), flip);
        let rgba: Vec<u8> = rgb.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect();
        let (rgba, w, h) = match framing {
            None => (rgba, w, h),
            Some((g, full_width, side)) => framed(&rgba, (w, h), g, full_width, side),
        };
        (crate::thumbnails::to_screen(rgba, screen), w, h)
    }

    /// The framing pass over an opaque RGBA copy, one pixel after another.
    fn framed(rgba: &[u8], (w, h): (usize, usize), g: &Geometry, full_width: f64, side: usize) -> (Vec<u8>, usize, usize) {
        let input = oni_graph::Rect::new(0, 0, w as u32, h as u32);
        let scale = w as f64 / full_width;
        let e = oni_pipeline::geometry::extent(g, input, scale);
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

    #[test]
    fn the_stand_in_is_laid_to_the_byte_as_its_four_passes_laid_it() {
        let (w, h) = (37, 23);
        let rgb: Vec<u8> = (0..w * h * 3).map(|i| ((i * 7919) % 251) as u8).collect();
        let crop = oni_settings::cg::Rect { x: 0.12, y: 0.2, width: 0.7, height: 0.65 };
        let geometries = [
            Geometry::default(),
            Geometry { quarter_turns: 1, ..Geometry::default() },
            Geometry { quarter_turns: 3, ..Geometry::default() },
            Geometry { crop, ..Geometry::default() },
            Geometry { angle: 2.5, ..Geometry::default() },
            Geometry { mirrored: true, ..Geometry::default() },
            Geometry { mirrored_vertically: true, ..Geometry::default() },
            Geometry { crop, angle: 2.5, ..Geometry::default() },
        ];
        for flip in 0..8 {
            let upright = embedded::upright(flip, (w, h));
            let full_width = 2.0 * upright.0 as f64;
            for screen in [Screen::Srgb, Screen::DisplayP3] {
                let carry = ToScreen::new(screen);
                assert_eq!(laid(&rgb, (w, h), flip, None, &carry), passes(&rgb, (w, h), flip, None, screen), "flip {flip} as decoded");
                // A side under the frame's and one over it: the copy read smaller, and read at its own size.
                for side in [20, 100] {
                    for g in &geometries {
                        let framing = Framing::new(g, upright, full_width, side);
                        let whole = passes(&rgb, (w, h), flip, Some((g, full_width, side)), screen);
                        assert_eq!(laid(&rgb, (w, h), flip, Some(&framing), &carry), whole, "flip {flip}, side {side}, {g:?}");
                    }
                }
            }
        }
        // Twin: one code moved in the photo is seen, so a pass that strays by one code fails the comparison.
        let mut moved = rgb.clone();
        moved[rgb.len() / 2] += 1;
        assert_ne!(laid(&rgb, (w, h), 0, None, &ToScreen::new(Screen::Srgb)), passes(&moved, (w, h), 0, None, Screen::Srgb));
    }

    /// The first two RAWs of the reference roll: a camera's JPEG at the canvas's sides, as decoded and cropped at an angle.
    #[test]
    fn a_camera_s_jpeg_is_laid_to_the_byte_as_its_four_passes_laid_it() {
        let Some(dir) = oni_fixtures::raw_dir("a camera's JPEG laid as its four passes laid it") else { return };
        let raw = |p: &Path| oni_decode::is_raw(p) && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("._"));
        let mut raws: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).filter(|p| raw(p)).collect();
        raws.sort();
        let tilted = Geometry { crop: oni_settings::cg::Rect { x: 0.06, y: 0.07, width: 0.86, height: 0.84 }, angle: 1.7, ..Geometry::default() };
        let (screen, carry) = (Screen::DisplayP3, ToScreen::new(Screen::DisplayP3));
        for path in raws.iter().take(2) {
            let e = embedded::embedded(path).expect("a preview");
            let embedded::Preview::Jpeg(bytes) = e.preview else { panic!("a NEF's preview is a JPEG") };
            let full_width = oni_decode::full_size(path).expect("its size").0 as f64;
            for side in [2560, 1836] {
                let (rgb, w, h) = rgb_of(&bytes, side).expect("its JPEG decodes");
                assert!(laid(&rgb, (w, h), e.flip, None, &carry) == passes(&rgb, (w, h), e.flip, None, screen), "{side} as decoded");
                let framing = Framing::new(&tilted, embedded::upright(e.flip, (w, h)), full_width, side);
                let whole = passes(&rgb, (w, h), e.flip, Some((&tilted, full_width, side)), screen);
                assert!(laid(&rgb, (w, h), e.flip, Some(&framing), &carry) == whole, "{side} cropped at an angle");
                // Twin: the quarter turn the other way is another picture.
                assert!(laid(&rgb, (w, h), 5, None, &carry) != passes(&rgb, (w, h), 6, None, screen));
            }
        }
    }
}
