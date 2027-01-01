//! The Frontier SP-3000 as a paper, its look baked from its measured table (`scripts/paper-looks.py`): its greys, the
//! space its table is read in, its hues, Lighting on the negative, the GPU its reference. Each verdict has a twin.

mod common;
#[path = "paper/frames.rs"]
mod frames;
#[path = "paper/table.rs"]
mod table;

use common::{V4, error, graph, judge, lift_of, mapped, noise, oklab, unlifted, whole};
use frames::*;
use oni_graph::Image;
use oni_pipeline::{conversion, film, stages};
use oni_render::{PAPER_CURVE_NODES, Paper, cpu};
use oni_settings::tone::Print;
use oni_settings::{PaperStock, PipelineSettings, VirtualStock};
use table::{centile, constrained, median};

const FRONTIER: PaperStock = PaperStock::of("fujifilm-frontier-sp-3000");

fn on_frontier(s: PipelineSettings) -> PipelineSettings {
    PipelineSettings { print_paper: Some(FRONTIER), ..s }
}

/// The frames the print is read on: a negative, a digital photo, black and white.
fn frames() -> [(&'static str, PipelineSettings); 3] {
    [("negative", on_frontier(prepared_negative())), ("digital", on_frontier(digital())), ("black and white", on_frontier(mono()))]
}

fn paper_of(s: &PipelineSettings) -> Paper {
    conversion::stage47(s).paper().expect("a negative on the Frontier")
}

/// The log exposure the Frontier's window spans.
fn latitude() -> f32 {
    oni_pipeline::paper::sheet(FRONTIER).expect("its look").latitude
}

#[derive(serde::Deserialize)]
struct Look {
    provenance: Provenance,
}

#[derive(serde::Deserialize)]
struct Provenance {
    neutral: Neutral,
}

/// The table's neutral line the bake laid the window on: each channel's density along green's, and the white's green.
#[derive(serde::Deserialize)]
struct Neutral {
    white: f64,
    green: Vec<f64>,
    red: Vec<f64>,
    blue: Vec<f64>,
}

fn neutral() -> Neutral {
    serde_json::from_str::<Look>(&FRONTIER.entry().expect("shipped").look).expect("the Frontier's look").provenance.neutral
}

/// The window's shares a node of the table holds: each channel's density read back along its own branch of the neutral
/// line, held at its ends, over the white's green.
fn shares_of(n: &Neutral, x: [f64; 3]) -> [f32; 3] {
    std::array::from_fn(|c| {
        let branch = [&n.red, &n.green, &n.blue][c];
        let mut pairs: Vec<(f64, f64)> = branch.iter().zip(&n.green).map(|(d, g)| (*d, *g)).collect();
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let k = pairs.partition_point(|p| p.0 <= x[c]).clamp(1, pairs.len() - 1) - 1;
        let t = ((x[c] - pairs[k].0) / (pairs[k + 1].0 - pairs[k].0)).clamp(0.0, 1.0);
        ((pairs[k].1 + t * (pairs[k + 1].1 - pairs[k].1)) / n.white) as f32
    })
}

/// Median and p90 turn, in degrees, of `p`'s Oklab hue at rest from the measured table's on its constrained nodes where
/// both are coloured, the table's light laid between the same ends.
fn against(p: &Paper) -> (f64, f64) {
    let n = neutral();
    let to709 = |v: [f32; 3]| -> [f64; 3] {
        let m = [[1.660_49, -0.587_641, -0.072_850], [-0.124_550, 1.132_9, -0.008_349], [-0.018_150, -0.100_579, 1.118_73]];
        std::array::from_fn(|r| (0..3).map(|c| m[r][c] * f64::from(v[c])).sum::<f64>().clamp(0.0, 1.0))
    };
    let decoded = |v: f64| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    let e: Vec<f64> = constrained()
        .iter()
        .map(|(x, code)| {
            let srgb = code.map(|v| decoded(v.clamp(0.0, 1.0)) as f32);
            // The table's light carried to the working space as the paper's is.
            let table = p.ended(std::array::from_fn(|r| (0..3).map(|c| p.primaries[r][c] * srgb[c]).sum::<f32>()));
            let (got, want) = (oklab(to709(p.shown(in_working(shares_of(&n, *x))))), oklab(to709(table)));
            let turn = (got[2].atan2(got[1]) - want[2].atan2(want[1])).to_degrees().rem_euclid(360.0);
            if got[1].hypot(got[2]).min(want[1].hypot(want[2])) > 0.03 { turn.min(360.0 - turn) } else { f64::NAN }
        })
        .filter(|v: &f64| !v.is_nan())
        .collect();
    (median(&e), centile(&e, 0.9))
}

/// The table's light, sRGB, in the working space.
const SRGB_TO_2020: [[f32; 3]; 3] = [[0.627_404, 0.329_283, 0.043_313], [0.069_097, 0.919_54, 0.011_362], [0.016_391, 0.088_013, 0.895_595]];

/// The working space's light in sRGB.
fn in_srgb(v: [f32; 3]) -> [f64; 3] {
    let m = [[1.660_49, -0.587_641, -0.072_850], [-0.124_550, 1.132_9, -0.008_349], [-0.018_150, -0.100_579, 1.118_73]];
    std::array::from_fn(|r| (0..3).map(|c| m[r][c] * f64::from(v[c])).sum())
}

/// The window's shares whose light is the one sRGB `shares` hold.
fn in_working(shares: [f32; 3]) -> [f32; 3] {
    let i = oni_render::cpu::inversion([shares[0], shares[1], shares[2], 1.0]);
    std::array::from_fn(|r| {
        let v: f32 = (0..3).map(|c| SRGB_TO_2020[r][c] * i[c]).sum();
        if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
    })
}

/// The Oklab hue in degrees and chroma of a working-space light.
fn hue_and_chroma(v: [f32; 3]) -> (f64, f64) {
    let lab = oklab(in_srgb(v));
    (lab[2].atan2(lab[1]).to_degrees(), lab[1].hypot(lab[2]))
}

/// What `p` keeps of the pure inversion's chroma over a ring of twelve colours a scan holds, and its turn of a vivid red.
fn kept_and_red(p: &Paper, gain: f32) -> (f64, f64) {
    let both = |t: [f32; 3]| {
        let i = oni_render::cpu::inversion([t[0], t[1], t[2], 1.0]);
        (hue_and_chroma([i[0], i[1], i[2]]), hue_and_chroma(p.shown(t.map(|u| unlifted(u, gain)))))
    };
    let ring: Vec<_> = (0..12).map(|i| both(std::array::from_fn(|c| 0.5 + 0.12 * ((i as f32 * 30.0).to_radians() - c as f32 * 2.094_395).cos()))).collect();
    let (held, all) = ring.iter().fold((0.0, 0.0), |(a, b), (inverted, print)| (a + print.1, b + inverted.1));
    let (inverted, print) = both([0.6, 0.15, 0.12]);
    (held / all, print.0 - inverted.0)
}

/// The furthest under none any share of the window prints in sRGB, a colour past that space's own.
fn past_srgb(p: &Paper) -> f64 {
    let at = |i: usize| (i % 9) as f32 / 8.0;
    (0..729).flat_map(|i| in_srgb(p.shown([at(i), at(i / 9), at(i / 81)]))).map(|v| -v).fold(0.0, f64::max)
}

const WORKING: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

#[test]
fn its_table_read_in_its_own_srgb_keeps_a_scans_chroma_and_hue_and_no_colour_prints_past_srgb() {
    let p = paper_of(&frames()[0].1);
    let gain = lift_of(FRONTIER);
    let ((kept, red), past) = (kept_and_red(&p, gain), past_srgb(&p));
    // Twins: its light alone carried back, a quarter of the chroma leaves; turned 7° with it, a red turns pink; its table
    // laid on the working primaries, a vivid colour prints past sRGB.
    let (dulled, _) = kept_and_red(&Paper { reads: WORKING, ..p }, gain);
    let turned = [[0.617_958, 0.392_286, -0.010_244], [0.062_787, 0.897_7, 0.039_512], [0.077_076, 0.005_969, 0.916_955]];
    let (_, pink) = kept_and_red(&Paper { reads: WORKING, primaries: turned, ..p }, gain);
    let wide = past_srgb(&Paper { reads: WORKING, primaries: WORKING, ..p });
    println!("the Frontier keeps {kept:.2} of the inversion's chroma, a red turned {red:+.1}°, {past:.4} past sRGB");
    println!("twins: half carried {dulled:.2}, turned {pink:+.1}°, on the working primaries {wide:.2} past sRGB");
    assert!(red.abs() < 8.0 && past < 1e-3, "{kept} {red} {past}");
    assert!(dulled < 0.8 * kept && pink < -4.0 && wide > 0.1, "{dulled} {pink} {wide}");
}

#[test]
fn its_greys_print_crystal_archives_tone_a_tenth_softer_and_its_colours_keep_their_tables_hue() {
    let p = paper_of(&frames()[0].1);
    let dpii = conversion::stage47(&PipelineSettings { print_paper: Some(oni_settings::PaperStock::of("fujifilm-crystal-archive-digital-dpii")), ..frames()[0].1.clone() }).paper().unwrap();
    let gain = lift_of(FRONTIER) - lift_of(oni_settings::PaperStock::of("fujifilm-crystal-archive-digital-dpii"));
    let tone = |q: &Paper, stops: f32| (0..=32).map(|i| q.shown([unlifted(i as f32 / 32.0, -stops); 3])).map(|v| 0.2627 * v[0] + 0.678 * v[1] + 0.0593 * v[2]).collect::<Vec<_>>();
    let apart = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(x, y)| (x - y).abs()).fold(0.0f32, f32::max);
    // DP II's tone before its lift, turned about 18 % of light at 0.9 its slope on two arcs of odds, its ends held.
    let arc = |t: f32, a: f32| a * t / (1.0 + (a - 1.0) * t);
    let softer = |v: f32| if v < 0.184 { 0.184 * arc(v / 0.184, 1.0 / 0.9) } else { 0.184 + 0.816 * arc((v - 0.184) / 0.816, 0.9) };
    let want: Vec<f32> = tone(&dpii, gain).into_iter().map(softer).collect();
    let off = apart(&tone(&p, 0.0), &want);
    // Its hue on the nodes its table's measurements constrain, its tone another paper's.
    let (med, p90) = against(&p);
    println!("the Frontier's grey within {off:.1e} of Crystal Archive's tone softened; its hue {med:.1}° from its table's at the median, {p90:.1}° at p90");
    assert!(off < 2e-3 && med < 7.0 && p90 < 16.0, "{off} {med} {p90}");
    // Twins: a tenth of a log brighter misses the tone, and the dyes unmixed, each channel its own grey, turn the hues.
    let shifted: [[f32; 3]; PAPER_CURVE_NODES] = std::array::from_fn(|i| p.amounts([p.curve_low + p.curve_step * i as f32 - 0.1 / latitude(); 3]));
    assert!(apart(&tone(&Paper { curves: shifted, ..p }, 0.0), &want) > 1e-2);
    assert!(apart(&tone(&dpii, gain), &want) > 2e-3, "DP II's own tone is another");
    let greys: [[f32; 3]; PAPER_CURVE_NODES] = std::array::from_fn(|i| p.dyed(p.amounts([p.curve_low + p.curve_step * i as f32; 3])));
    let (med, p90) = against(&Paper { curves: greys, crosstalk: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], ..p });
    println!("twin, no crosstalk: its hue {med:.1}° at the median, {p90:.1}° at p90");
    assert!(med > 7.0 || p90 > 16.0, "{med} {p90}");
}

/// How far from neutral `p`'s neutral shares print between pure ends, the most of any channel's cube root of its light
/// off green's along the window.
fn strays(p: &Paper) -> f32 {
    let pure = *p;
    (0..=32)
        .map(|i| pure.shown([i as f32 / 32.0; 3]).map(|v| v.max(0.0).cbrt()))
        .map(|v| (v[0] - v[1]).abs().max((v[2] - v[1]).abs()))
        .fold(0.0, f32::max)
}

#[test]
fn the_rest_prints_a_grey_neutral_along_the_window_with_no_offset_of_the_machines() {
    for (label, s) in frames() {
        let p = conversion::stage47(&s).paper().expect(label);
        assert!(conversion::printing(&s).unwrap().filtration.is_none(), "{label}: a machine's print, no enlarger");
        println!("{label}: a grey strays {:.4} from neutral, pick {:?}, white {:?}", strays(&p), p.pick, p.white);
        assert!(strays(&p) < 0.03, "{label}: {}", strays(&p));
        // Twin: a tenth of a log more on red tints the greys.
        if label != "black and white" {
            let shifted: [[f32; 3]; PAPER_CURVE_NODES] = std::array::from_fn(|i| {
                let t = p.curve_low + p.curve_step * i as f32;
                [p.amounts([t + 0.1 / latitude(); 3])[0], p.curves[i][1], p.curves[i][2]]
            });
            let redder = Paper { curves: shifted, ..p };
            let pure = |q: &Paper| Paper { pick: q.printed([0.0; 3]), white: q.printed([1.0; 3]), ..*q };
            println!("  twin, a tenth of a log redder: {:.4}", strays(&pure(&redder)));
            assert!(strays(&pure(&redder)) > 0.03, "{label}: {}", strays(&pure(&redder)));
        }
    }
}

#[test]
fn lighting_moves_the_negative_it_prints_and_the_enlarger_stays_at_rest() {
    let luma = |v: V4| 0.2627 * v[0] + 0.678 * v[1] + 0.0593 * v[2];
    for (label, s) in frames() {
        let rest = paper_of(&s);
        let was = cpu::stage47(grey_scan(&s), &conversion::stage47(&s));
        let moves: [(&str, fn(&mut Print)); 3] =
            [("Exposure +1", |p| p.exposure += 1.0), ("Contrast 0.3", |p| p.contrast = 0.3), ("warmer", |p| p.set_filters(Print::TEMPERATURE_AXIS))];
        for (name, f) in moves {
            let mut t = s.clone();
            f(&mut t.print);
            let k = conversion::stage47(&t);
            let p = k.paper().unwrap();
            // Black and white reads no filter.
            let filtered = name == "warmer" && label == "black and white";
            assert!(k.negative.is_some() != filtered, "{label}, {name}: Lighting lays its move on the negative");
            assert_eq!((p.curve_low, p.crosstalk), (rest.curve_low, rest.crosstalk), "{label}, {name}: the paper at its rest");
            let is = cpu::stage47(grey_scan(&s), &k);
            println!("{label}, {name}: the grey's luma {:.4} from {:.4}, red over blue {:.3} from {:.3}", luma(is), luma(was), is[0] / is[2], was[0] / was[2]);
            match name {
                "Exposure +1" => assert!(luma(is) > luma(was) * 1.1, "{label}"),
                "Contrast 0.3" => assert!((luma(is) / luma(was) - 1.0).abs() < 0.02, "{label}: the grey held"),
                // The grey's densities keep their weight on the negative; the paper's dark tones turn that into 0.13 of light.
                _ if label != "black and white" => assert!((luma(is) / luma(was) - 1.0).abs() < 0.15 && is[0] / is[2] > was[0] / was[2] * 1.05, "{label}"),
                _ => assert!(is == was, "{label}: black and white reads no filter"),
            }
        }
        // Twin: at rest Lighting lays nothing on the negative.
        assert!(conversion::stage47(&s).negative.is_none());
    }
}

#[test]
fn the_gpu_prints_the_frontier_as_its_reference_does() {
    let Some(mut g) = graph("the_gpu_prints_the_frontier_as_its_reference_does") else { return };
    let stock = film::stock(VirtualStock::of("kodak-portra-800"));
    let (w, h) = (31, 19);
    let mut pixels: Vec<V4> = noise(w, h, 17, 0.0, 1.5).iter().map(|p| cpu::virtual_negative(*p, &stock.kernel, &stock.table)).collect();
    let edges: [V4; 5] = [[0.0, 0.0, 0.0, 1.0], [1.0, 1.0, 1.0, 1.0], [-0.1, 0.2, 0.3, 1.0], [3.0, 2.0, 1.0, 1.0], [1e-6, 0.4, 0.002, 0.5]];
    pixels[..edges.len()].copy_from_slice(&edges);
    let source = g.upload(w, h, &pixels).unwrap();
    let light = |mut s: PipelineSettings| {
        (s.print.exposure, s.print.contrast, s.print.shadows, s.print.highlights) = (s.print.exposure + 0.7, 0.2, 0.1, -0.1);
        s.print.set_filters([0.2, -0.1, 0.0]);
        (s.print.black_point, s.print.white_point, s.print.black_lift, s.print.white_lift) = (0.03, 0.05, 0.0, 0.0);
        s
    };
    for (label, s) in frames() {
        let lit = light(s);
        let k = conversion::stage47(&lit);
        let out = whole(&mut g, &stages::converted(Image::new(&source), &k));
        let reference = mapped(&pixels, |p| cpu::stage47(p, &k));
        // Twin: half a stop more on the enlarger.
        let twin = conversion::stage47(&PipelineSettings { print: Print { exposure: lit.print.exposure + 0.5, ..lit.print }, ..lit.clone() });
        let twin = mapped(&pixels, |p| cpu::stage47(p, &twin));
        judge(&format!("Frontier, lit {label}, on pure black"), &out, &reference, &twin);
        let (e, t) = (error(&out, &reference), error(&out, &twin));
        assert!(e < 1.5e-5 && t > 1e-2, "{label}: {e:.2e}, twin {t:.2e}");
        // Its lifts at rest lay the pick on pure black; on the paper's marks the clipped print is laid on its own ends.
        let ends = oni_pipeline::paper::ends(&own_ends(lit.clone()));
        let clipped = mapped(&reference, cpu::output_clip);
        let lifted = error(&clipped, &mapped(&reference, |p| cpu::output_ended(p, &ends)));
        println!("{label}: its own ends move the print {lifted:.1e}, its pick printed at {:?}", ends.black);
        assert!(lifted > 0.0, "{label}");
    }
}
