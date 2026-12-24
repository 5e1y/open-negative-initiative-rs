//! Every virtual negative develops its own sheet's contrast over a photo's whole range (`scripts/film-tones.py`): black,
//! grey and white in one place for all, a light's steps from the grey scaled as its sheet's are over its family's mean.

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

/// A film's grey, its layers' mean share of their windows, on its profile's log exposure.
struct Film {
    key: String,
    stock: String,
    kind: String,
    log_exposure: Vec<f64>,
    share: Vec<f64>,
    /// Its sheet's density above its least, the layers' mean; a black and white film's curve.
    sheet: Vec<f64>,
}

fn mean_above_least(rows: &[Vec<f64>], white: Option<&[f64]>) -> Vec<f64> {
    let low = |c: usize| rows.iter().map(|r| r[c]).fold(f64::INFINITY, f64::min);
    let n = rows[0].len();
    rows.iter().map(|r| (0..n).map(|c| (r[c] - low(c)) / white.map_or(1.0, |w| w[c] - low(c))).sum::<f64>() / n as f64).collect()
}

/// Each negative's virtual films, its pushes included, but the neutral ones.
fn films() -> Vec<Film> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../oni-settings/stocks");
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "json") || path.file_name().unwrap().to_string_lossy().starts_with('.') {
            continue;
        }
        let stock: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let kind = stock["type"].as_str().unwrap_or_default().to_string();
        if !matches!(kind.as_str(), "colour-negative" | "cine-negative" | "black-and-white") {
            continue;
        }
        let developed = stock["developments"].as_array().into_iter().flatten().map(|d| &d["film"]);
        for b in std::iter::once(&stock["film"]).chain(developed).filter(|b| b.is_object() && b["neutral"].as_bool() != Some(true)) {
            let (data, curves) = (&b["profile"]["data"], rows(&b["curves"]));
            let log_exposure = numbers(&data["log_exposure"]);
            let layer = |c: usize| curves.iter().map(|r| r[c]).collect::<Vec<_>>();
            let tops: Vec<f64> = (0..3).map(|c| interp(white(), &log_exposure, &layer(c))).collect();
            let sheet = match data["sheet_density_curves"].is_array() {
                true => mean_above_least(&rows(&data["sheet_density_curves"]), None),
                false => numbers(&data["density_curve"]),
            };
            out.push(Film {
                key: b["key"].as_str().unwrap().into(),
                stock: stock["key"].as_str().unwrap().into(),
                share: mean_above_least(&curves, Some(&tops)),
                kind: kind.clone(),
                log_exposure,
                sheet,
            });
        }
    }
    out
}

fn logit(share: f64) -> f64 {
    (share / (1.0 - share)).ln()
}

/// How much further `share` holds two lights `stops` either side of a grey apart than the screen's code does.
fn contrast(share: impl Fn(f64) -> f64, stops: f64) -> f64 {
    let (at, screen) = (stops * 2f64.log10(), |x: f64| code(10f64.powf(x - white())));
    (logit(share(at)) - logit(share(-at))) / (logit(screen(at)) - logit(screen(-at)))
}

#[test]
fn every_negative_develops_its_sheets_contrast_between_ends_no_film_moves() {
    let all = films();
    assert!(all.len() > 70, "{} negatives", all.len());
    let step = 2f64.log10();
    // Vision3's sheets lay their grey a quarter of a log under the exposure metered.
    let shift = |f: &Film| if f.kind == "cine-negative" && f.stock != "kodak-verita200d" { 0.25 } else { 0.0 };
    let steepness = |f: &Film| {
        let at = |x: f64| interp(x + shift(f), &f.log_exposure, &f.sheet);
        at(step) - at(-step)
    };
    let photo: Vec<f64> = all.iter().filter(|f| f.kind == "colour-negative" && !f.key.contains("push")).map(steepness).collect();
    let mean = photo.iter().sum::<f64>() / photo.len() as f64;
    let wanted = |f: &Film| (steepness(f) / mean).powf(0.8);
    for f in &all {
        let share = |x: f64| interp(x, &f.log_exposure, &f.share);
        assert!(f.log_exposure[0] <= -2.7, "{}: its sheet clips the shadows under {}", f.key, f.log_exposure[0]);
        assert!(f.share.windows(2).all(|p| p[1] > p[0]), "{}: its curve falls", f.key);
        assert!((share(0.0) - code(10f64.powf(-white()))).abs() < 0.004, "{}: its grey stands at {:.4}", f.key, share(0.0));
        // Six stops under a grey is a deep shadow on every film, never cut to black nor veiled.
        assert!((0.005..0.06).contains(&share(-6.0 * step)), "{}: a deep shadow at {:.4}", f.key, share(-6.0 * step));
        if f.kind != "black-and-white" {
            let (held, sheet) = (contrast(share, 1.0), wanted(f));
            assert!((held - sheet).abs() < 0.035, "{}: contrast {held:.3}, its sheet's {sheet:.3}", f.key);
        }
    }
    // Twin: one tone for all, the screen's code, is refused on a soft film's sheet and on a hard one's.
    for key in ["kodak-portra-800", "fujifilm-superia-200"] {
        let f = all.iter().find(|f| f.key == key).unwrap();
        assert!((1.0 - wanted(f)).abs() > 0.08, "{key}'s sheet passes for its family's mean");
    }
    let of = |key: &str| {
        let f = all.iter().find(|f| f.key == key).unwrap_or_else(|| panic!("{key} missing"));
        contrast(|x| interp(x, &f.log_exposure, &f.share), 1.0)
    };
    let order = ["foma-retropan-320", "ilford-hp5-plus", "kodak-tri-x-400", "ilford-pan-f-plus"].map(of);
    assert!(order.windows(2).all(|p| p[0] < p[1]), "black and white films from soft to hard: {order:?}");
}
