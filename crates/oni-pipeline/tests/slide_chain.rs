//! A slide on a negative's chain: its scan's light shown as it is, never turned over, and a channel at or under the
//! sensor's noise read as the densest film, black, on every pipe a slide takes; the GPU its reference. Each has a twin.

mod common;

use common::{V4, graph, judge, mapped, whole};
use oni_graph::Image;
use oni_pipeline::{conversion, stages};
use oni_render::{Stage47, cpu};
use oni_settings::{ConversionMode, PaperStock, PipelineSettings, VirtualStock};

/// A slide as Prepare lays it: its black on a density the scan still resolves, above the axis' rest.
fn prepared() -> PipelineSettings {
    let mut s = PipelineSettings::rest(ConversionMode::Positive, true);
    for l in [&mut s.levels.red, &mut s.levels.green, &mut s.levels.blue] {
        l.black = 1.2;
    }
    s
}

/// Every pipe a slide takes: at rest and prepared on ONI Flat, Lighting moved, on a paper, its colours compressed,
/// under Secret Sauce, and a digital photo shot on a reversal film, its file laid as a person's own.
fn pipes() -> Vec<(&'static str, PipelineSettings)> {
    common::with_reversal_films();
    let mut lit = prepared();
    (lit.print.exposure, lit.print.contrast, lit.print.shadows) = (1.0, 0.3, 0.2);
    lit.print.set_filters([0.2, -0.1, 0.0]);
    let mut compressed = prepared();
    compressed.print.colour_compression = Some(2.5);
    let mut sauce = prepared();
    sauce.print.shoulder = 50.0;
    vec![
        ("at rest", PipelineSettings::rest(ConversionMode::Positive, true)),
        ("prepared", prepared()),
        ("lit", lit),
        ("on Endura Premier", PipelineSettings { print_paper: Some(PaperStock::of("kodak-endura-premier")), ..prepared() }),
        ("compressed", compressed),
        ("Secret Sauce", sauce),
        ("digital on Velvia 100", PipelineSettings::rest(ConversionMode::Digital, true).on_stock(VirtualStock::of("fujifilm-velvia-100"))),
    ]
}

/// The scan's red where the window's black lies, at the frame's gains.
fn black_red(s: &PipelineSettings) -> f32 {
    let pedestal = oni_settings::axis::density_axis::pedestal(s.density_ceiling);
    10f32.powf(-oni_pipeline::paper::printed_ends(s).0[0]) / s.gains.stops[0].exp2() - pedestal
}

/// Deep blues, a sky and a dark grey, each with its red from the window's black down through nothing to well under it.
fn chart(black: f32) -> Vec<V4> {
    let grounds = [[0.04, 0.3], [0.2, 0.6], [0.02, 0.02]];
    let reds = [black, 0.5 * black, 0.0, -1e-4, -1e-3, -1e-2, -0.1, -1.0];
    grounds.iter().flat_map(|[g, b]| reds.iter().map(move |r| [*r, *g, *b, 1.0])).collect()
}

/// Whether every red at or under the black prints no brighter than the black does, finite, and pure black on ONI Flat
/// at rest; else what prints brighter.
fn dark_under_noise(s: &PipelineSettings) -> Result<(), String> {
    let k = conversion::stage47(s);
    let chart = chart(black_red(s));
    let out = mapped(&chart, |p| cpu::stage47(p, &k));
    let flat = s.paper().is_none() && s.print == PipelineSettings::rest(ConversionMode::Positive, true).print;
    for (row, printed) in out.chunks(8).enumerate() {
        let at_black = printed[0][0];
        for (i, p) in printed.iter().enumerate().skip(1) {
            let red = chart[row * 8 + i][0];
            if !p.iter().all(|v| v.is_finite()) || p[0] > at_black + 1e-4 || (flat && p[0] > 1e-4) {
                return Err(format!("red {red} prints {:?}, the black {at_black}", p));
            }
        }
    }
    Ok(())
}

#[test]
fn a_red_under_the_noise_prints_as_the_densest_film_on_every_slide_pipe() {
    for (label, s) in pipes() {
        assert!(s.reads_positive(), "{label}");
        dark_under_noise(&s).unwrap_or_else(|e| panic!("{label}: {e}"));
    }
    // Twin: read as a negative, a red at nothing is the densest negative and prints bright.
    let negative = PipelineSettings::rest(ConversionMode::Negative, true);
    assert!(dark_under_noise(&negative).is_err());
}

#[test]
fn a_slide_shows_its_light_as_it_is_never_turned_over() {
    let ramp: Vec<V4> = (0..40).map(|i| [0.002 * 1.18f32.powi(i); 3]).map(|v| [v[0], v[1], v[2], 1.0]).collect();
    let luma = |s: &PipelineSettings| -> Vec<f32> {
        let k = conversion::stage47(s);
        ramp.iter().map(|p| cpu::stage47(*p, &k)).map(|v| (0..3).map(|c| oni_render::LUMA[c] * v[c]).sum()).collect()
    };
    for (label, s) in pipes() {
        let shown = luma(&s);
        assert!(shown.windows(2).all(|w| w[1] >= w[0]) && shown[39] > shown[0] + 0.5, "{label}: {shown:?}");
    }
    // Twin: a negative turns the same ramp over, its clearest scan its darkest print.
    let negative = luma(&PipelineSettings::rest(ConversionMode::Negative, true));
    assert!(negative[0] > negative[39] + 0.5, "{negative:?}");
}

#[test]
fn the_gpu_reads_a_slide_as_its_reference_does() {
    let Some(mut g) = graph("the_gpu_reads_a_slide_as_its_reference_does") else { return };
    for (label, s) in pipes() {
        let pixels = chart(black_red(&s)).into_iter().chain(common::noise(8, 4, 3, -0.01, 1.0)).collect::<Vec<_>>();
        let source = g.upload(pixels.len() as u32, 1, &pixels).unwrap();
        let k = conversion::stage47(&s);
        let shown = |v: V4| [v[0].clamp(0.0, 1.0), v[1].clamp(0.0, 1.0), v[2].clamp(0.0, 1.0), v[3]];
        let out = mapped(&whole(&mut g, &stages::converted(Image::new(&source), &k)), shown);
        let twin = Stage47 { invert: 1.0, ..k };
        judge(label, &out, &mapped(&pixels, |q| shown(cpu::stage47(q, &k))), &mapped(&pixels, |q| shown(cpu::stage47(q, &twin))));
    }
}
