//! Auto Lighting: each photo's white placed on its own lights and its exposure printed for its highlights, read
//! through the frame as it renders, so the key writes Lighting's White point and Exposure and nothing else.

use crate::plane::Plane;
use crate::reader::{Copy, Reader};
use crate::truncate::Stage;
use crate::window::measurement_windows;
use oni_settings::PipelineSettings;
use oni_settings::tone::Print;

/// The share of the frame's pixels the white leaves under it, their brightest channel read once specks and grain are
/// taken out; past it, dust and grain decide where the white lands.
pub const WHITE_QUANTILE: f32 = 0.9999;

/// The frame's highlights, the share of its brightest shares under them, read as its white is.
pub const HIGHLIGHTS_QUANTILE: f32 = 0.995;

/// Where the highlights print, a share of the window under its white: as a printer prints for them, never for the
/// frame's middle, so a night lit by its lamps stays a night.
pub const HIGHLIGHTS: f32 = 0.9;

/// The sRGB code of a light, carried on past one as the inversion's curve is.
fn code(l: f32) -> f32 {
    if l <= 0.003_130_8 { l * 12.92 } else { 1.055 * l.max(0.0).powf(1.0 / 2.4) - 0.055 }
}

/// The frame as Lighting at rest shows it, its filters kept, on no paper, so each channel reads its window's share.
fn at_rest(s: &PipelineSettings) -> PipelineSettings {
    let p = &s.print;
    PipelineSettings {
        print: Print { red: p.red, green: p.green, blue: p.blue, ..Print::default() },
        print_paper: None,
        legacy_print: None,
        ..s.clone()
    }
}

/// The frame rendered as it reads in its measuring windows, each window's pixels as a grid, rows top first: the picture
/// clear of its holder and its film's edges, so a perforation or a rebate's lettering never stands for its lights.
fn windows(r: &mut Reader, copy: Copy, s: &PipelineSettings) -> Option<Vec<(usize, usize, Vec<[f32; 4]>)>> {
    let image = r.image(copy, s, Stage::ManualCurves)?;
    let e = image.extent();
    if e.is_empty() {
        return None;
    }
    let plane = Plane::new(e.w as usize, e.h as usize, r.graph.render(&image, e, None).ok()?);
    let mut seen = measurement_windows(&plane.extent(), s);
    if seen.is_empty() {
        seen = vec![plane.extent()];
    }
    Some(seen.iter().map(|w| plane.bitmap(w)).collect())
}

/// Each pixel's brightest share through a 3 × 3 median, so a speck or a grain alone never stands for the frame's lights.
pub fn brightest_shares(w: usize, h: usize, pixels: &[[f32; 4]]) -> Vec<f32> {
    let top: Vec<Option<f32>> = pixels.iter().map(|p| (p[3] > 0.5).then(|| code(p[0].max(p[1]).max(p[2])))).collect();
    let mut out = Vec::with_capacity(w * h);
    let mut around = Vec::with_capacity(9);
    for y in 0..h {
        for x in 0..w {
            if top[y * w + x].is_none() {
                continue;
            }
            around.clear();
            for yy in y.saturating_sub(1)..(y + 2).min(h) {
                for xx in x.saturating_sub(1)..(x + 2).min(w) {
                    around.extend(top[yy * w + xx]);
                }
            }
            around.sort_by(f32::total_cmp);
            out.push(around[around.len() / 2]);
        }
    }
    out
}

/// The share `q` of `values` lies under, `None` on no value.
pub fn quantile(mut values: Vec<f32>, q: f32) -> Option<f32> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(f32::total_cmp);
    let at = ((values.len() - 1) as f32 * q).round() as usize;
    Some(values[at.min(values.len() - 1)])
}

/// The frame's lights as `s` shows them: `WHITE_QUANTILE` of its brightest shares in its measuring windows.
pub fn lights(r: &mut Reader, copy: Copy, s: &PipelineSettings) -> Option<f32> {
    quantile(shares(r, copy, s)?, WHITE_QUANTILE)
}

/// The White point that lays the frame's lights, read with Lighting at rest, on white.
pub fn white_point(r: &mut Reader, copy: Copy, s: &PipelineSettings) -> Option<f32> {
    let lights = lights(r, copy, &at_rest(s))?;
    Some((1.0 - lights).clamp(Print::POINT_RANGE.0, Print::POINT_RANGE.1))
}

/// The frame's brightest shares as `s` shows them, in its measuring windows, through a 3 × 3 median.
fn shares(r: &mut Reader, copy: Copy, s: &PipelineSettings) -> Option<Vec<f32>> {
    Some(windows(r, copy, s)?.iter().flat_map(|(w, h, pixels)| brightest_shares(*w, *h, pixels)).collect())
}

/// The frame's highlights as `s` shows them: `HIGHLIGHTS_QUANTILE` of its brightest shares in its measuring windows.
pub fn highlights(r: &mut Reader, copy: Copy, s: &PipelineSettings) -> Option<f32> {
    quantile(shares(r, copy, s)?, HIGHLIGHTS_QUANTILE)
}

/// The Exposure that prints the frame's highlights on `HIGHLIGHTS`, its White point at `white`: bisection on the frame
/// as it renders, Exposure moving every tone between the window's held ends, so the lights stay where the white put them.
pub fn exposure(r: &mut Reader, copy: Copy, s: &PipelineSettings, white: f32) -> Option<f32> {
    let mut lit = at_rest(s);
    lit.print.white_point = white;
    let mut printed = |stops: f32| -> Option<f32> {
        lit.print.exposure = stops;
        highlights(r, copy, &lit)
    };
    let (mut low, mut high) = Print::EXPOSURE_RANGE;
    if printed(high)? <= HIGHLIGHTS {
        return Some(high);
    }
    if printed(low)? >= HIGHLIGHTS {
        return Some(low);
    }
    for _ in 0..12 {
        let at = 0.5 * (low + high);
        if printed(at)? < HIGHLIGHTS { low = at } else { high = at }
    }
    Some(0.5 * (low + high))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_speck_alone_never_reaches_the_frame_s_lights_where_a_lit_patch_does() {
        let (w, h) = (40, 40);
        let mut pixels = vec![[0.2f32, 0.2, 0.2, 1.0]; w * h];
        pixels[5 * w + 5] = [4.0, 4.0, 4.0, 1.0];
        let tops = brightest_shares(w, h, &pixels);
        assert!(tops.iter().all(|t| (*t - code(0.2)).abs() < 1e-6), "a lone speck is taken out");
        // Twin: a 3 × 3 patch as bright stays, so the median keeps a light that has a size.
        for y in 10..13 {
            for x in 10..13 {
                pixels[y * w + x] = [4.0, 4.0, 4.0, 1.0];
            }
        }
        let tops = brightest_shares(w, h, &pixels);
        assert!(tops.iter().any(|t| (*t - code(4.0)).abs() < 1e-5));
        assert_eq!(quantile(vec![0.1, 0.5, 0.9], 1.0), Some(0.9));
        assert_eq!(quantile(Vec::new(), 0.5), None);
    }
}
