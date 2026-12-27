//! A photo's preview, what the canvas shows while ONI decodes it: a RAW's own JPEG, any other file read small, framed
//! as the photo is, read in a few milliseconds where the decode takes hundreds.

use crate::display::{Params, Screen};
use crate::render;
use crate::thumbnails::ToScreen;
use oni_decode::embedded;
use oni_settings::PipelineSettings;
use oni_settings::frame::Geometry;
use std::path::Path;

/// `path`'s preview framed as its photo is (`geometry`), as RGBA on `screen`'s primaries no longer than `side`: a RAW's
/// own JPEG, any other file as it holds itself. `None` for a RAW carrying none, or a file no reader takes.
pub fn preview(path: &Path, side: usize, screen: Screen, geometry: &Geometry) -> Option<(Vec<u8>, usize, usize)> {
    if !oni_decode::decodes_via_mosaic(path) {
        return read_small(path, side, screen, geometry, false);
    }
    let (rgb, (w, h), flip) = camera_s(path, side)?;
    // A photo framed as its file holds it reads the JPEG as decoded, the canvas scaling it.
    let framing = if geometry.is_neutral() {
        None
    } else {
        Some(Framing::new(geometry, embedded::upright(flip, (w, h)), oni_decode::full_size(path)?.0 as f64, side))
    };
    Some(laid(&rgb, (w, h), flip, framing.as_ref(), &ToScreen::new(screen)))
}

/// `preview` with the room `settings` lay past the photo left clear, so it stands where the render lands.
pub fn shown(path: &Path, side: usize, screen: Screen, settings: &PipelineSettings) -> Option<(Vec<u8>, usize, usize)> {
    let (rgba, w, h) = preview(path, side, screen, &settings.geometry)?;
    let around = oni_pipeline::film_edge::around(settings, oni_graph::Rect::new(0, 0, w as u32, h as u32));
    let (aw, ah) = (around.w as usize, around.h as usize);
    if (aw, ah) == (w, h) {
        return Some((rgba, w, h));
    }
    let mut out = vec![0; aw * ah * 4];
    for (y, row) in rgba.chunks_exact(w * 4).enumerate() {
        let at = ((y as i32 - around.y) * around.w as i32 - around.x) as usize * 4;
        out[at..at + w * 4].copy_from_slice(row);
    }
    Some((out, aw, ah))
}

/// `path`'s preview unframed, as RGBA in sRGB, its colours those the file shows rather than its bare channels: what a
/// reading of its colours takes.
pub(crate) fn as_shown(path: &Path, side: usize) -> Option<(Vec<u8>, usize, usize)> {
    if oni_decode::decodes_via_mosaic(path) {
        return preview(path, side, Screen::Srgb, &Geometry::default());
    }
    read_small(path, side, Screen::Srgb, &Geometry::default(), true)
}

/// The preview a RAW's camera left in it as RGB rows, decoded no smaller than `side` needs, its sides and the `flip` that
/// turns it upright; a picture cut from a scan takes its part of the scan's.
pub(crate) fn camera_s(path: &Path, side: usize) -> Option<(Vec<u8>, (usize, usize), i32)> {
    let cut = oni_settings::cut::of(path);
    let scan = cut.as_ref().map_or(path, |c| &c.scan);
    let wanted = match cut {
        Some(_) => {
            let long = |p: &Path| oni_decode::full_size(p).map(|(w, h)| w.max(h));
            side * long(scan)? / long(path)?.max(1)
        }
        None => side,
    };
    let e = embedded::embedded(scan)?;
    let (rgb, w, h) = match e.preview {
        embedded::Preview::Jpeg(bytes) => rgb_of(&bytes, wanted)?,
        embedded::Preview::Rgb { width, height, pixels } => (pixels, width, height),
    };
    let Some(cut) = cut else { return Some((rgb, (w, h), e.flip)) };
    let (x, y, wide, high) = oni_decode::under(&cut.frame, (0, 0, w, h), e.flip);
    let part = rgb.chunks_exact(w * 3).skip(y).take(high).flat_map(|row| &row[x * 3..(x + wide) * 3]).copied().collect();
    Some((part, (wide, high), e.flip))
}

/// A file carrying no JPEG read no longer than `side`, its codes as it holds them, or as it shows them where
/// `converted`, carried to `screen`, then framed.
fn read_small(path: &Path, side: usize, screen: Screen, geometry: &Geometry, converted: bool) -> Option<(Vec<u8>, usize, usize)> {
    let d = render::glance(path, side as f64, converted)?;
    let (w, h) = (d.linear.width, d.linear.height);
    let rgba = render::encoded(&d.linear, &Params::new(screen, w as u32, h as u32, 0), 1);
    let rgb: Vec<u8> = rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    let framing = (!geometry.is_neutral()).then(|| Framing::new(geometry, (w, h), d.full_width, side));
    // Already on the screen's primaries: carried as an sRGB screen carries, unchanged.
    Some(laid(&rgb, (w, h), 0, framing.as_ref(), &ToScreen::new(Screen::Srgb)))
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
    fn new(g: &Geometry, (w, h): (usize, usize), full_width: f64, side: usize) -> Framing {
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
pub(crate) fn rgb_of(bytes: &[u8], side: usize) -> Option<(Vec<u8>, usize, usize)> {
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

#[cfg(test)]
mod framed_tests {
    use super::*;
    use oni_settings::frame::Geometry;

    /// A picture read for its colours gives the codes any viewer shows; its channels laid bare are not those.
    #[test]
    fn a_picture_is_read_as_it_shows() {
        let file = oni_fixtures::scratch("preview-as-shown").join("Sand.png");
        image::RgbImage::from_pixel(64, 48, image::Rgb([225, 169, 84])).save(&file).unwrap();
        let near = |(rgba, _, _): (Vec<u8>, usize, usize)| rgba[..3].iter().zip([225u8, 169, 84]).all(|(a, b)| a.abs_diff(b) <= 2);
        assert!(near(as_shown(&file, 64).unwrap()));
        // Twin: the canvas's glance, on the file's bare channels, oversaturates the same sand.
        assert!(!near(preview(&file, 64, Screen::Srgb, &Geometry::default()).unwrap()));
    }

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

#[cfg(test)]
mod read_small_tests {
    use super::{as_shown, preview};
    use crate::display::{Params, Screen};
    use crate::render;
    use oni_settings::frame::Geometry;

    /// A file carrying no JPEG stands on its own codes read as its gallery tile reads them, no inversion, framed as its
    /// photo is.
    #[test]
    fn a_file_with_no_jpeg_is_read_small_as_its_tile_reads_it_and_framed() {
        let dir = std::env::temp_dir().join(format!("oni-preview-small-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("scan.tif");
        image::RgbImage::from_fn(40, 20, |x, _| image::Rgb(if x < 20 { [200, 120, 60] } else { [30, 60, 90] })).save(&path).unwrap();
        let (rgba, w, h) = preview(&path, 2560, Screen::Srgb, &Geometry::default()).expect("a TIFF reads");
        assert_eq!((w, h), (40, 20));
        let tile = render::decode_alone(&path, Some(2560.0)).unwrap().linear;
        let tiled = render::encoded(&tile, &Params::new(Screen::Srgb, 40, 20, 0), 1);
        assert!(rgba.iter().zip(&tiled).all(|(a, b)| a.abs_diff(*b) <= 1), "{:?} {:?}", &rgba[..4], &tiled[..4]);
        let mut g = Geometry::default();
        g.crop = oni_settings::cg::Rect { x: 0.0, y: 0.0, width: 0.5, height: 1.0 };
        let (cropped, w, h) = preview(&path, 2560, Screen::Srgb, &g).unwrap();
        assert_eq!((w, h), (20, 20), "framed as the photo is");
        assert!(cropped.chunks_exact(4).all(|p| p[0].abs_diff(tiled[0]) <= 1), "its left half alone");
        // Twin: the right half's code is another.
        assert!(tiled[39 * 4].abs_diff(tiled[0]) > 100);
        assert_eq!(preview(&path, 10, Screen::Srgb, &Geometry::default()).map(|(_, w, h)| (w, h)), Some((10, 5)), "no longer than the side asked");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
