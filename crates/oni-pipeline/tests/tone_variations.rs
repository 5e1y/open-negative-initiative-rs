//! Every virtual negative's curves keep only its tone's variation on its family's mean, laid on the screen's code: the
//! Tone block's paper is the digital chain's one tone curve. Its twin, the film's whole tone, is refused.

use std::path::Path;

use oni_pipeline::film::{GREY, saturation};
use serde_json::Value;

/// The log exposure about a grey where the sensor's saturation exposes the film: each layer's white.
fn white() -> f64 {
    (saturation() as f64 / GREY as f64).log10()
}

fn code(light: f64) -> f64 {
    if light <= 0.0031308 { 12.92 * light } else { 1.055 * light.abs().powf(1.0 / 2.4) - 0.055 }
}

fn interp(x: f64, xs: &[f64], ys: &[f64]) -> f64 {
    if x <= xs[0] {
        return ys[0];
    }
    if x >= xs[xs.len() - 1] {
        return ys[ys.len() - 1];
    }
    let i = xs.partition_point(|v| *v <= x) - 1;
    ys[i] + (ys[i + 1] - ys[i]) * (x - xs[i]) / (xs[i + 1] - xs[i])
}

fn numbers(v: &Value) -> Vec<f64> {
    v.as_array().unwrap().iter().map(|n| n.as_f64().unwrap()).collect()
}

fn rows(v: &Value) -> Vec<Vec<f64>> {
    v.as_array().unwrap().iter().map(numbers).collect()
}

struct Mean {
    log_exposure: Vec<f64>,
    share: Vec<f64>,
}

fn means() -> (Mean, Mean) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/tone-means.json");
    let v: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let mean = |k: &str| {
        let (le, d) = (numbers(&v[k]["log_exposure"]), numbers(&v[k]["density"]));
        let top = interp(white(), &le, &d);
        Mean { share: d.iter().map(|x| x / top).collect(), log_exposure: le }
    };
    (mean("colour"), mean("silver"))
}

/// Each negative's blocks but the neutral film's: (stock key, its family's colour, log exposure, its curves, its tone).
fn blocks() -> Vec<(String, bool, Vec<f64>, Vec<Vec<f64>>, Vec<Vec<f64>>)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../oni-settings/stocks");
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "json") || path.file_name().unwrap().to_string_lossy().starts_with('.') {
            continue;
        }
        let stock: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let colour = match stock["type"].as_str() {
            Some("colour-negative" | "cine-negative") => true,
            Some("black-and-white") => false,
            _ => continue,
        };
        let developed = stock["developments"].as_array().into_iter().flatten().map(|d| &d["film"]);
        for b in std::iter::once(&stock["film"]).chain(developed).filter(|b| b.is_object()) {
            if b["neutral"].as_bool() == Some(true) {
                continue;
            }
            let key = b["key"].as_str().unwrap_or_default().to_string();
            let le = numbers(&b["profile"]["data"]["log_exposure"]);
            assert!(b["tone"].is_array(), "{key} keeps no tone as fitted");
            out.push((key, colour, le, rows(&b["curves"]), rows(&b["tone"])));
        }
    }
    out
}

/// The most a layer's `curves` departs, in its window's share, from the screen's code plus its `tone`'s departure from
/// `mean`, where the bake's monotone hold leaves the curve its own.
fn departure(le: &[f64], curves: &[Vec<f64>], tone: &[Vec<f64>], mean: &Mean) -> f64 {
    let mut worst: f64 = 0.0;
    for c in 0..curves[0].len() {
        let layer = |rows: &[Vec<f64>]| -> Vec<f64> { rows.iter().map(|r| r[c]).collect() };
        let (t, k) = (layer(tone), layer(curves));
        let low = t.iter().cloned().fold(f64::INFINITY, f64::min);
        let top = interp(white(), le, &t);
        let mut held = f64::NEG_INFINITY;
        for (i, x) in le.iter().enumerate() {
            let laid = code(10f64.powf(x - white())) + (t[i] - low) / (top - low) - interp(*x, &mean.log_exposure, &mean.share);
            if laid >= held {
                worst = worst.max(((k[i] - low) / (top - low) - laid).abs());
            }
            held = held.max(laid);
        }
    }
    worst
}

#[test]
fn every_negative_keeps_its_tones_variation_on_its_familys_mean_and_its_whole_tone_is_refused() {
    let (colour, silver) = means();
    let all = blocks();
    assert!(all.len() > 60, "{} negatives", all.len());
    for (key, is_colour, le, curves, tone) in &all {
        let mean = if *is_colour { &colour } else { &silver };
        let d = departure(le, curves, tone, mean);
        assert!(d < 1e-5, "{key}: its curves depart {d:.6} of its window from its tone's variation");
    }
    // Twin: a film developing its whole tone, the curve the Tone block's would stack on, is refused.
    for wanted in ["kodak-portra-800", "kodak-ektar-100"] {
        let (key, _, le, _, tone) = all.iter().find(|b| b.0 == wanted).unwrap_or_else(|| panic!("{wanted} missing"));
        let d = departure(le, tone, tone, &colour);
        assert!(d > 0.01, "{key}'s whole tone passes as its variation ({d:.4})");
    }
}
