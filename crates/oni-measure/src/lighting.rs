//! Auto Lighting: each photo's white placed on its own lights and its exposure on its own middle, read through the
//! frame as it renders, so the key writes Lighting's White point and Exposure and nothing else.

use crate::plane::Plane;
use crate::reader::{Copy, Reader};
use crate::truncate::Stage;
use crate::window::measurement_windows;
use oni_settings::PipelineSettings;
use oni_settings::tone::Print;

/// The share of the frame's pixels the white leaves under it, their brightest channel read once specks and grain are
/// taken out; past it, dust and grain decide where the white lands.
pub const WHITE_QUANTILE: f32 = 0.9999;

/// The light the frame's middle is placed on: its log-mean luminance on an 18.4 % grey.
pub const MIDDLE: f32 = 0.184;

/// Rec. 2020's luminance weights, the working space's.
const LUMA: [f32; 3] = [0.2627, 0.6780, 0.0593];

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
    let shares: Vec<f32> = windows(r, copy, s)?.iter().flat_map(|(w, h, pixels)| brightest_shares(*w, *h, pixels)).collect();
    quantile(shares, WHITE_QUANTILE)
}

/// The White point that lays the frame's lights, read with Lighting at rest, on white.
pub fn white_point(r: &mut Reader, copy: Copy, s: &PipelineSettings) -> Option<f32> {
    let lights = lights(r, copy, &at_rest(s))?;
    Some((1.0 - lights).clamp(Print::POINT_RANGE.0, Print::POINT_RANGE.1))
}

/// The frame's log-mean luminance, a sheet's gutter left out and its black held at a floor.
pub fn log_mean(pixels: &[[f32; 4]]) -> Option<f32> {
    let logs: Vec<f64> = pixels.iter().filter(|p| p[3] > 0.5).map(|p| f64::from((LUMA[0] * p[0] + LUMA[1] * p[1] + LUMA[2] * p[2]).max(1e-4)).ln()).collect();
    (!logs.is_empty()).then(|| (logs.iter().sum::<f64>() / logs.len() as f64).exp() as f32)
}

/// The frame's middle as `s` shows it: its log-mean luminance in its measuring windows.
pub fn middle(r: &mut Reader, copy: Copy, s: &PipelineSettings) -> Option<f32> {
    let pixels: Vec<[f32; 4]> = windows(r, copy, s)?.into_iter().flat_map(|(_, _, p)| p).collect();
    log_mean(&pixels)
}

/// The Exposure that lays the frame's middle on `MIDDLE`, its White point at `white`: bisection on the frame as it
/// renders, Exposure raising every tone between the window's held ends.
pub fn exposure(r: &mut Reader, copy: Copy, s: &PipelineSettings, white: f32) -> Option<f32> {
    let mut lit = at_rest(s);
    lit.print.white_point = white;
    let mut middle = |stops: f32| -> Option<f32> {
        lit.print.exposure = stops;
        middle(r, copy, &lit)
    };
    let (mut low, mut high) = Print::EXPOSURE_RANGE;
    if middle(high)? <= MIDDLE {
        return Some(high);
    }
    if middle(low)? >= MIDDLE {
        return Some(low);
    }
    for _ in 0..12 {
        let at = 0.5 * (low + high);
        if middle(at)? < MIDDLE { low = at } else { high = at }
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
