//! Auto Lighting: each photo's white placed on its own lights and its exposure lifting its highlights, read once
//! through the frame as it renders at rest, so the key writes Lighting's White point and Exposure and nothing else.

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

thread_local! {
    /// The frames this thread rendered for Lighting's readings, which a press of Auto makes once.
    static READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The frames rendered so far on this thread for Lighting's readings.
pub fn reads() -> usize {
    READS.get()
}

/// The sRGB code of a light, carried on past one as the inversion's curve is.
pub(crate) fn code(l: f32) -> f32 {
    if l <= 0.003_130_8 { l * 12.92 } else { 1.055 * l.max(0.0).powf(1.0 / 2.4) - 0.055 }
}

/// The frame as Lighting at rest shows it, its filters kept, on no paper, so each channel reads its window's share.
pub(crate) fn at_rest(s: &PipelineSettings) -> PipelineSettings {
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
pub(crate) fn windows(r: &mut Reader, copy: Copy, s: &PipelineSettings) -> Option<Vec<(usize, usize, Vec<[f32; 4]>)>> {
    READS.set(READS.get() + 1);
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
    let top = in_bands(h, &|ys| pixels[ys.start * w..ys.end * w].iter().map(|p| (p[3] > 0.5).then(|| code(p[0].max(p[1]).max(p[2])))).collect());
    medians(w, h, &top)
}

/// `each` on bands of the frame's `h` rows across the cores, its rows in order, as a key reads a frame some fifteen
/// times and a Prepare every frame of its roll.
pub(crate) fn in_bands<T: Send>(h: usize, each: &(dyn Fn(std::ops::Range<usize>) -> Vec<T> + Sync)) -> Vec<T> {
    let bands = std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, h.max(1));
    let band = h.div_ceil(bands);
    std::thread::scope(|scope| {
        let parts: Vec<_> = (0..bands).map(|i| scope.spawn(move || each((i * band).min(h)..((i + 1) * band).min(h)))).collect();
        parts.into_iter().flat_map(|p| p.join().expect("a band of shares")).collect()
    })
}

/// Each present pixel's `top` through a 3 × 3 median of the present ones around it.
pub(crate) fn medians(w: usize, h: usize, top: &[Option<f32>]) -> Vec<f32> {
    let medians = in_bands(h, &|ys| {
        let mut out = Vec::with_capacity(ys.len() * w);
        for y in ys {
            for x in 0..w {
                if top[y * w + x].is_none() {
                    continue;
                }
                let (mut around, mut n) = ([0.0f32; 9], 0);
                for yy in y.saturating_sub(1)..(y + 2).min(h) {
                    for xx in x.saturating_sub(1)..(x + 2).min(w) {
                        if let Some(v) = top[yy * w + xx] {
                            around[n] = v;
                            n += 1;
                        }
                    }
                }
                out.push(Some(*around[..n].select_nth_unstable_by(n / 2, f32::total_cmp).1));
            }
        }
        out
    });
    medians.into_iter().flatten().collect()
}

/// The share `q` of `values` lies under, `None` on no value.
pub fn quantile(mut values: Vec<f32>, q: f32) -> Option<f32> {
    selected(&mut values, q)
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

/// Auto Lighting in one reading of the frame at rest: its White point on its lights, then the Exposure that lifts its
/// highlights onto `HIGHLIGHTS` under that white; the frame's two quantiles read on one render.
pub fn auto(r: &mut Reader, copy: Copy, s: &PipelineSettings) -> Option<(f32, f32)> {
    let rest = at_rest(s);
    placed(shares(r, copy, &rest)?, per_stop(&rest))
}

/// The White point on the lights of the frame's brightest `shares` at rest, and the Exposure lifting its highlights.
pub(crate) fn placed(mut shares: Vec<f32>, per_stop: f32) -> Option<(f32, f32)> {
    let lights = selected(&mut shares, WHITE_QUANTILE)?;
    let highlights = selected(&mut shares, HIGHLIGHTS_QUANTILE)?;
    let white = (1.0 - lights).clamp(Print::POINT_RANGE.0, Print::POINT_RANGE.1);
    Some((white, lifted(highlights, white, per_stop)))
}

/// The share `q` of `values` lies under, `values` reordered around it.
fn selected(values: &mut [f32], q: f32) -> Option<f32> {
    let last = values.len().checked_sub(1)?;
    let at = ((last as f32 * q).round() as usize).min(last);
    Some(*values.select_nth_unstable_by(at, f32::total_cmp).1)
}

/// The gain one stop of Exposure lays on every tone share's odds on `s`, as the chain builds it: none on a projected
/// slide, whose Exposure develops it again instead.
pub fn per_stop(s: &PipelineSettings) -> f32 {
    let one = PipelineSettings { print: Print { exposure: 1.0, ..s.print }, ..s.clone() };
    oni_pipeline::conversion::stage47(&one).negative.map_or(0.0, |n| n.odds)
}

/// The Exposure lifting highlights at share `h`, read at rest, onto `HIGHLIGHTS` under the nearer of the White point
/// `white` and the window's white, each stop gaining their odds by `per_stop`. Exposure holds the window's white, so its
/// target stays inside the window, and it only lifts: highlights printing higher would need odds without bound.
pub fn lifted(h: f32, white: f32, per_stop: f32) -> f32 {
    let target = HIGHLIGHTS * (1.0 - white).min(1.0);
    if per_stop <= 0.0 || !(h > 0.0 && h < target) {
        return 0.0;
    }
    let odds = |u: f32| (u / (1.0 - u)).ln();
    ((odds(target) - odds(h)) / per_stop).clamp(Print::EXPOSURE_RANGE.0, Print::EXPOSURE_RANGE.1)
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

    /// The median and the quantile as a plain sort reads them, one pixel after another.
    fn sorted_medians(w: usize, h: usize, pixels: &[[f32; 4]], reach: usize) -> Vec<f32> {
        let top: Vec<Option<f32>> = pixels.iter().map(|p| (p[3] > 0.5).then(|| code(p[0].max(p[1]).max(p[2])))).collect();
        let mut out = Vec::new();
        for y in 0..h {
            for x in 0..w {
                if top[y * w + x].is_none() {
                    continue;
                }
                let mut around: Vec<f32> = Vec::new();
                for yy in y.saturating_sub(reach)..(y + reach + 1).min(h) {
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

    #[test]
    fn exposure_lifts_highlights_inside_the_window_it_holds_and_never_lowers_them() {
        let per_stop = 0.6;
        // A white inside the window: highlights at half its share are lifted onto `HIGHLIGHTS` under it.
        let stops = lifted(0.4, 0.2, per_stop);
        let k = (stops * per_stop).exp();
        assert!(((k * 0.4 / (1.0 + (k - 1.0) * 0.4)) / 0.8 - HIGHLIGHTS).abs() < 1e-5, "{stops}");
        // A white past the window's: highlights at the window's 0.98 stay, where its own white's 0.9 is out of reach.
        assert_eq!(lifted(0.98, -0.166, per_stop), 0.0);
        assert!(lifted(0.5, -0.166, per_stop) > 0.0, "lower ones are lifted onto the window's own");
        // Twins: highlights above the target keep Exposure at rest, and a target past the window runs to the range's end.
        assert_eq!(lifted(0.95, 0.0, per_stop), 0.0);
        let unbounded = |h: f32, white: f32| {
            let odds = |u: f32| (u / (1.0 - u)).ln();
            let target: f32 = HIGHLIGHTS * (1.0 - white);
            if target < 1.0 { (odds(target) - odds(h)) / per_stop } else { f32::INFINITY }
        };
        assert!(unbounded(0.98, -0.166).clamp(Print::EXPOSURE_RANGE.0, Print::EXPOSURE_RANGE.1) == Print::EXPOSURE_RANGE.1);
        assert!(unbounded(0.99, -0.03) < -3.0, "lowering highlights by the white takes stops off the frame");
    }

    #[test]
    fn the_shares_read_in_bands_are_the_plain_sort_s_on_any_height_and_with_holes() {
        let mut seed = 7u32;
        let mut next = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1 << 24) as f32
        };
        for (w, h) in [(37, 23), (5, 1), (64, 61)] {
            let pixels: Vec<[f32; 4]> = (0..w * h).map(|_| [next() * 1.2, next(), next(), if next() < 0.1 { 0.0 } else { 1.0 }]).collect();
            let shares = brightest_shares(w, h, &pixels);
            assert_eq!(shares, sorted_medians(w, h, &pixels, 1), "{w} × {h}");
            for q in [0.0, 0.5, 0.995, 0.9999, 1.0] {
                let mut sorted = shares.clone();
                sorted.sort_by(f32::total_cmp);
                let at = ((sorted.len() - 1) as f32 * q).round() as usize;
                assert_eq!(quantile(shares.clone(), q), Some(sorted[at]));
            }
            // Twin: a median over the row alone reads other shares.
            if h > 1 {
                assert_ne!(shares, sorted_medians(w, h, &pixels, 0));
            }
        }
    }
}
