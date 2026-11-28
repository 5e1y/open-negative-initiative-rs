//! A pale sky whose blue reaches the window's white keeps its grain under every Lighting slider and colour tool with no
//! paper, no speckle where the blue's grain crosses the white: each move's growth under its ceiling. Each verdict has a twin.

mod common;
#[path = "paper/frames.rs"]
mod frames;

use common::{V4, noise};
use frames::*;
use oni_pipeline::conversion;
use oni_pipeline::negative::SHARE_FOOT;
use oni_render::{Stage47, cpu};
use oni_settings::PipelineSettings;
use oni_settings::spectrogram::Band;

/// Each channel's share of the sky and its grain's spread, measured on roll #8's DSC_6449 at rest.
const SKY: [f32; 3] = [0.86, 0.91, 1.0];
const GRAIN: [f32; 3] = [0.01, 0.01, 0.039];

/// Each pixel's share of the window, its grain uniform about the sky's.
fn sky() -> Vec<[f32; 3]> {
    noise(64, 64, 11, -1.0, 1.0).iter().map(|n| std::array::from_fn(|c| SKY[c] + n[c] * GRAIN[c] * 3f32.sqrt())).collect()
}

fn scanned(s: &PipelineSettings, shares: &[[f32; 3]]) -> Vec<V4> {
    let (bare, densest) = oni_pipeline::paper::film_ends(s);
    shares.iter().map(|t| scan_at(s, std::array::from_fn(|c| bare[c] + t[c] * (densest[c] - bare[c])))).collect()
}

fn printed(pixels: &[V4], k: &Stage47) -> Vec<[f32; 3]> {
    pixels.iter().map(|p| cpu::stage47(*p, k)).map(|v| [v[0], v[1], v[2]]).collect()
}

/// The share a print with no paper shows, its light's sRGB code.
fn code(x: f32) -> f32 {
    if x <= 0.003_130_8 { 12.92 * x } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 }
}

/// Each channel's spread of the print's screen code.
fn spread(print: &[[f32; 3]]) -> [f64; 3] {
    std::array::from_fn(|c| {
        let mean = print.iter().map(|p| f64::from(code(p[c]))).sum::<f64>() / print.len() as f64;
        (print.iter().map(|p| (f64::from(code(p[c])) - mean).powi(2)).sum::<f64>() / print.len() as f64).sqrt()
    })
}

/// The print's grain over the rest's, worst channel.
fn growth(print: &[[f32; 3]], rest: &[[f32; 3]]) -> f64 {
    let (now, before) = (spread(print), spread(rest));
    (0..3).map(|c| now[c] / before[c].max(1e-4)).fold(0.0, f64::max)
}

/// Every Lighting slider and colour tool, strong, and the sky's own edit on DSC_6449, each with the most it may spread the
/// sky's grain: a quarter over what its curve, holding the white at a bounded slope, lays on this sky.
fn moves() -> Vec<(&'static str, fn(&mut PipelineSettings), f64)> {
    vec![
        ("Exposure +1", |s| s.print.exposure += 1.0, 1.0),
        ("Exposure -1", |s| s.print.exposure -= 1.0, 2.0),
        ("Contrast +0.5", |s| s.print.contrast = 0.5, 1.0),
        ("Contrast -0.5", |s| s.print.contrast = -0.5, 1.9),
        ("Shadows +0.25, Highlights -0.25", |s| (s.print.shadows, s.print.highlights) = (0.25, -0.25), 1.9),
        ("filters R -2, B +2", |s| s.print.set_filters([-2.0, 0.0, 2.0]), 2.4),
        ("filters R +2, B -2", |s| s.print.set_filters([2.0, 0.0, -2.0]), 3.0),
        ("Exposure +0.36, filters R -2, B +2", |s| {
            s.print.exposure += 0.36;
            s.print.set_filters([-2.0, 0.0, 2.0]);
        }, 2.3),
        ("Saturation +60 %", |s| s.density = 0.6, 2.5),
        ("mixer", |s| {
            s.spectrogram.set(Band::Red, -20.0, 0.8, -0.6);
            s.spectrogram.set(Band::Blue, 25.0, -0.5, 0.8);
        }, 1.8),
    ]
}

#[test]
fn a_sky_at_the_windows_white_keeps_its_grain_under_the_colour_tools_and_the_filters() {
    let shares = sky();
    for (label, s) in [("no paper, negative", unpapered(prepared_negative())), ("no paper, digital", unpapered(digital()))] {
        let rest = printed(&scanned(&s, &shares), &conversion::stage47(&s));
        for (name, f, most) in moves() {
            let mut moved = s.clone();
            f(&mut moved);
            let k = conversion::stage47(&moved);
            let grown = growth(&printed(&scanned(&s, &shares), &k), &rest);
            // Twins: the whole move gated by the channel nearest an end, or the moves read to the window's ends.
            let inside: Vec<[f32; 3]> = shares.iter().map(|t| t.map(|v| v.clamp(SHARE_FOOT, 1.0 - SHARE_FOOT))).collect();
            let free = printed(&scanned(&s, &inside), &k);
            let gated: Vec<[f32; 3]> = shares
                .iter()
                .zip(&inside)
                .zip(&free)
                .map(|((t, r), p)| {
                    let near = t.iter().map(|&v| (v.min(1.0 - v) / SHARE_FOOT).clamp(0.0, 1.0)).fold(1.0f32, f32::min);
                    let share: [f32; 3] = std::array::from_fn(|c| t[c] + near * (code(p[c]) - r[c]));
                    let shown = cpu::inversion([share[0], share[1], share[2], 1.0]);
                    [shown[0], shown[1], shown[2]]
                })
                .collect();
            let twin = growth(&gated, &rest);
            let open = oni_render::Development { foot: [1e-6; 3], top: [1.0 - 1e-6; 3], ..k.negative.unwrap().development.clone() };
            let stretched = Stage47 { negative: k.negative.map(|n| oni_render::Negative { development: Box::leak(Box::new(open)), ..n }), ..k };
            let wide = growth(&printed(&scanned(&s, &shares), &stretched), &rest);
            println!("{label}, {name}: the sky's grain {grown:.2} of its rest's, gated by its nearest channel {twin:.2}, read to the ends {wide:.2}");
            assert!(grown < most && twin.max(wide) > most, "{label}, {name}: {grown} {twin} {wide}");
        }
    }
}
