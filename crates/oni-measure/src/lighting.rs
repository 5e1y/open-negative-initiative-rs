//! Auto White Point: each photo's White point on its own lights, read once through the frame as Lighting shows it
//! before its points, so the key writes Lighting's White point and nothing else.

use crate::plane::Plane;
use crate::reader::{Copy, Reader};
use crate::truncate::Stage;
use crate::window::measurement_windows;
use oni_settings::PipelineSettings;
use oni_settings::tone::Print;

/// The share of the frame's pixels the white leaves under it, their brightest channel read once specks and grain are
/// taken out; past it, dust and grain decide where the white lands.
pub const WHITE_QUANTILE: f32 = 0.9999;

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

/// The frame as Lighting shows it before its points, on no paper: Exposure, Contrast and the filters laid, the points
/// and zones at rest, so each channel reads the share the White point stretches.
pub(crate) fn before_points(s: &PipelineSettings) -> PipelineSettings {
    let print = Print { black_point: 0.0, white_point: 0.0, shadows: 0.0, highlights: 0.0, ..s.print };
    PipelineSettings { print, print_paper: None, legacy_print: None, ..s.clone() }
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

/// The White point that lays the frame's lights on white, read on one render of the frame before its points.
pub fn white_point(r: &mut Reader, copy: Copy, s: &PipelineSettings) -> Option<f32> {
    white_on(shares(r, copy, &before_points(s))?)
}

/// The White point that lays the lights of the frame's brightest `shares`, read before its points, on white.
pub(crate) fn white_on(mut shares: Vec<f32>) -> Option<f32> {
    let lights = selected(&mut shares, WHITE_QUANTILE)?;
    Some((1.0 - lights).clamp(Print::POINT_RANGE.0, Print::POINT_RANGE.1))
}

/// The frame's brightest shares as `s` shows them, in its measuring windows, through a 3 × 3 median.
fn shares(r: &mut Reader, copy: Copy, s: &PipelineSettings) -> Option<Vec<f32>> {
    Some(windows(r, copy, s)?.iter().flat_map(|(w, h, pixels)| brightest_shares(*w, *h, pixels)).collect())
}

/// The share `q` of `values` lies under, `values` reordered around it.
fn selected(values: &mut [f32], q: f32) -> Option<f32> {
    let last = values.len().checked_sub(1)?;
    let at = ((last as f32 * q).round() as usize).min(last);
    Some(*values.select_nth_unstable_by(at, f32::total_cmp).1)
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
