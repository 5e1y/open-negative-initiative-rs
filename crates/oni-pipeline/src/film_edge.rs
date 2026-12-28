//! The film and the white a digital photo is shown in, laid past its print: the photo keeps every pixel, the frame grows.

use crate::{conversion, film, finishing, geometry, paper, stages};
use oni_graph::{Image, Rect};
use oni_render::{FilmEdge, HELD, LUMA, cpu};
use oni_settings::PipelineSettings;

/// The white past the holder, in millimetres of the film.
const WHITE: f64 = 0.5;
/// What the film shown without its holder leaves out along it, which its holder would soften, and adds across it.
const ALONE: [f64; 2] = [-0.05, 0.02];

/// The pixels laid on each side of a print of extent `photo`: across the picture, then down it.
fn margins(s: &PipelineSettings, photo: Rect) -> (i32, i32) {
    let (film, white) = (s.film_edge.film, s.film_edge.white);
    let side = |i: usize| {
        let film = if film { f64::from(HELD[i]) + if white { 0.0 } else { ALONE[i] } } else { 0.0 };
        film + if white { WHITE } else { 0.0 }
    };
    let k = f64::from(photo.w.min(photo.h)) / 24.0;
    let (along, across) = ((side(0) * k).round() as i32, (side(1) * k).round() as i32);
    if photo.h > photo.w { (across, along) } else { (along, across) }
}

/// Whether `s` lays an edge: a digital photo's alone.
fn lays(s: &PipelineSettings) -> bool {
    s.mode.is_digital() && s.sheet.is_none() && !s.film_edge.is_none()
}

/// A print of extent `photo` with what `s` lays past it.
pub fn around(s: &PipelineSettings, photo: Rect) -> Rect {
    if !lays(s) || photo.is_empty() {
        return photo;
    }
    let (x, y) = margins(s, photo);
    photo.outset(x, y)
}

/// The size of a print of `size` with what `s` lays past it.
pub fn grown(s: &PipelineSettings, size: (f64, f64)) -> (f64, f64) {
    let e = around(s, Rect::new(0, 0, size.0.round() as u32, size.1.round() as u32));
    (f64::from(e.w), f64::from(e.h))
}

/// The extent `s` shows of an input of extent `input`: stage 0's cut, then what is laid past it.
pub fn shown(s: &PipelineSettings, input: Rect, scale: f64) -> Rect {
    around(s, geometry::extent(&s.geometry, input, scale))
}

/// Where the photo lies on what `s` shows of an input of extent `input`, in fractions from its top left: x, y and its sides.
pub fn photo_in(s: &PipelineSettings, input: Rect, scale: f64) -> [f64; 4] {
    let photo = geometry::extent(&s.geometry, input, scale);
    let all = around(s, photo);
    let (w, h) = (f64::from(all.w.max(1)), f64::from(all.h.max(1)));
    [f64::from(photo.x - all.x) / w, f64::from(photo.y - all.y) / h, f64::from(photo.w) / w, f64::from(photo.h) / h]
}

/// The print of `s`'s film where no light reached it, through every setting the photo's own tones take, so whatever the
/// camera, nothing in the photo prints darker than the film round it.
pub fn unexposed(s: &PipelineSettings) -> [f32; 3] {
    let Some(f) = s.film() else { return paper::ends(s).black };
    // A vignette that darkens is exposure, whole at the corners the film lies against.
    let mut at = s.clone();
    at.print.exposure += at.vignette.stops.min(0.0);
    at.vignette.stops = 0.0;
    let mut v = cpu::stage47(film::shot(f.stock, [0.0, 0.0, 0.0, 1.0], film::exposure(s, f)), &conversion::stage47(&at));
    if let Some(k) = finishing::curves(&s.manual_curves) {
        v = cpu::curves(v, &k);
    }
    if let Some(k) = finishing::saturation(&finishing::sauce(s.secret_sauce.min(finishing::SAUCE_TOP))) {
        v = cpu::saturation_curve(v, &k);
    }
    if s.is_monochrome() {
        v = [(0..3).map(|c| LUMA[c] * v[c]).sum(); 4];
    }
    let [r, g, b, _] = cpu::output_ended(v, &paper::ends(s));
    [r, g, b]
}

/// `print` in the film and the white `s` lays round it, arranged by the photo's `seed`.
pub fn laid(print: Image, s: &PipelineSettings, seed: [u32; 2]) -> Image {
    if !lays(s) || print.extent().is_empty() {
        return print;
    }
    let photo = print.extent();
    let k = FilmEdge {
        photo: [photo.x, photo.y, photo.w as i32, photo.h as i32],
        film: s.film_edge.film,
        white: s.film_edge.white,
        silver: s.is_monochrome(),
        black: unexposed(s),
        seed,
    };
    print.then(stages::Edged { k, extent: around(s, photo) })
}
