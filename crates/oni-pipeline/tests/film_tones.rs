//! Every virtual negative takes its own sheet's contrast and its grey's tint over a photo's whole range, black, grey and
//! white in one place for all (`scripts/film-tones.py`).

use std::path::Path;

use oni_pipeline::conversion;
use oni_pipeline::film::{self, GREY, saturation};
use oni_render::{VirtualNegative, cpu};
use oni_settings::{ConversionMode, PipelineSettings, VirtualStock};
use oni_settings::stocks::VirtualEntry;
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

/// A colour film's grey a stop either side of the middle one: the tint its curves lay, and the one its sheet's give a scanner,
/// each layer less the three's mean.
fn tints(b: &Value) -> [[f64; 3]; 4] {
    let data = &b["profile"]["data"];
    let le = numbers(&data["log_exposure"]);
    let layer = |rows: &[Vec<f64>], c: usize| {
        let low = rows.iter().map(|r| r[c]).fold(f64::INFINITY, f64::min);
        rows.iter().map(|r| r[c] - low).collect::<Vec<f64>>()
    };
    let less_mean = |v: [f64; 3]| v.map(|x| x - v.iter().sum::<f64>() / 3.0);
    let (curves, fitted, sheet) = (rows(&b["curves"]), rows(&b["tone"]), rows(&data["sheet_density_curves"]));
    let share = |rows: &[Vec<f64>], x: f64| less_mean([0, 1, 2].map(|c| interp(x, &le, &layer(rows, c)) / interp(white(), &le, &layer(rows, c))));
    // Its bare film on black and its grey on grey, each layer reads its own density over its grey's.
    let read = |x: f64| [0, 1, 2].map(|c| interp(x, &le, &layer(&sheet, c)) / interp(0.0, &le, &layer(&sheet, c)));
    let scanned = |x: f64| {
        let rise = (read(x + 0.05).iter().sum::<f64>() - read(x - 0.05).iter().sum::<f64>()) / 0.3;
        less_mean(read(x)).map(|v| v / rise)
    };
    let laid = |x: f64| {
        let (now, before) = (share(&curves, x), share(&fitted, x));
        [0, 1, 2].map(|c| now[c] - before[c])
    };
    let stop = 2f64.log10();
    [laid(-stop), laid(stop), scanned(-stop), scanned(stop)]
}

#[test]
fn a_grey_takes_the_tint_its_sheet_gives_a_scanner() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../oni-settings/stocks");
    let (mut films, mut makers) = (Vec::new(), Vec::new());
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "json") || path.file_name().unwrap().to_string_lossy().starts_with('.') {
            continue;
        }
        let stock: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        if stock["type"] == "colour-negative" && stock["film"].is_object() && stock["film"]["neutral"].as_bool() != Some(true) {
            films.push(tints(&stock["film"]));
            makers.push(stock["brand"].as_str().unwrap().to_string());
        }
    }
    assert!(films.len() > 35, "{} colour negatives", films.len());
    // A film of no character is the mean of its makers' means: what a film reads apart from it is its own.
    let mean = |maker: &str, side: usize, c: usize| {
        let of: Vec<f64> = films.iter().zip(&makers).filter(|(_, m)| *m == maker).map(|(t, _)| t[side][c]).collect();
        of.iter().sum::<f64>() / of.len() as f64
    };
    let common = |side: usize, c: usize| (mean("Kodak", side, c) + mean("Fujifilm", side, c)) / 2.0;
    let own = |t: &[[f64; 3]; 4], side: usize| [0, 1, 2].map(|c| t[side][c] - common(side, c));
    // How alike the tints laid and the sheets' are, a film's read against the sheet `apart` places further.
    let alike = |apart: usize| {
        let (mut xy, mut xx, mut yy) = (0.0, 0.0, 0.0);
        for (i, laid) in films.iter().enumerate() {
            for side in 0..2 {
                let (a, b) = (own(laid, side), own(&films[(i + apart) % films.len()], side + 2));
                for c in 0..3 {
                    (xy, xx, yy) = (xy + a[c] * b[c], xx + a[c] * a[c], yy + b[c] * b[c]);
                }
            }
        }
        xy / (xx * yy).sqrt()
    };
    println!("tints alike their own sheets' {:.3}, another's {:.3}", alike(0), alike(7));
    assert!(alike(0) > 0.9, "a grey's tint is {:.3} alike its sheet's", alike(0));
    // Twin: another film's sheet does not pass for its own.
    assert!((1..films.len()).all(|apart| alike(apart) < 0.7), "twin: another film's sheet gives the same tints");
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

/// Each layer's density over the bare film, a share of its way to the sensor's white.
fn shares(k: &VirtualNegative, table: &[[f32; 4]], light: [f32; 3]) -> [f32; 3] {
    let d = cpu::virtual_dyes([light[0], light[1], light[2], 1.0], k, table);
    std::array::from_fn(|c| (d[c] - k.bare[c]) / k.span[c])
}

#[test]
fn a_vivid_colour_prints_deeper_on_a_colour_negative_and_a_grey_holds() {
    for stock in VirtualStock::sheets() {
        let s = film::stock(stock);
        let k = &s.kernel;
        if stock.is_silver() {
            assert_eq!(k.depth, 0.0, "{stock:?}: a silver layer has no colour to deepen");
            continue;
        }
        let flat = VirtualNegative { depth: 0.0, ..k.clone() };
        let fell = |light: [f32; 3]| {
            let (deep, plain) = (shares(k, &s.table, light), shares(&flat, &s.table, light));
            (0..3).map(|c| 1.0 - deep[c] / plain[c]).fold(0.0f32, f32::max)
        };
        // A daylit grey as the pipeline hands it to the film, blue on a tungsten one: a cast is no vivid colour.
        let scene = conversion::scene_white(&PipelineSettings::rest(ConversionMode::Digital, true).on_stock(stock)).unwrap();
        for h in -10..=6 {
            let v = GREY * 2f32.powf(h as f32 / 2.0);
            let lit = cpu::color_matrix([v, v, v, 1.0], &scene);
            assert!(fell([lit[0], lit[1], lit[2]]) < 0.02, "{stock:?}: a grey of {v} falls by {}", fell([lit[0], lit[1], lit[2]]));
        }
        // Each against the same film with no depth, its twin, where nothing falls.
        for light in [[0.30, 0.03, 0.02], [0.05, 0.25, 0.04], [0.02, 0.04, 0.30]] {
            assert!(fell(light) > 0.05, "{stock:?}: {light:?} falls by {}", fell(light));
        }
        // A light past the sensor's white burns every layer: no paper shows its layers apart.
        assert!(fell([3.0, 3.6, 4.2]) < 1e-6, "{stock:?}: a burnt white falls by {}", fell([3.0, 3.6, 4.2]));
    }
}

/// Ilford's and Foma's wedge spectrograms hold the light of their 2850 K lamp, which is no part of a film's sensitivity.
#[test]
fn a_makers_lamp_is_no_part_of_its_films_sensitivity() {
    let red = |entry: &VirtualEntry| {
        let s = film::bake_through(entry, [[0.0; 3]; 3]).unwrap();
        let printed = |c: [f32; 3]| cpu::virtual_dyes([c[0], c[1], c[2], 1.0], &s.kernel, &s.table)[1];
        // A pure red of a grey's luma, over that grey: what the film loves of red.
        printed([0.4294, 0.0473, 0.0112]) - printed([GREY; 3])
    };
    let lamp = |nm: f64| (nm * 1e-9).powi(-5) / ((1.4387769e-2 / (nm * 1e-9 * 2850.0)).exp() - 1.0);
    for key in ["ilford-hp5-plus", "ilford-delta-400", "ilford-fp4-plus"] {
        let entry = VirtualStock::of(key).entry();
        let mut profile: Value = serde_json::from_str(&entry.profile).unwrap();
        let nm = numbers(&profile["data"]["wavelengths"]);
        let lit: Vec<f64> = numbers(&profile["data"]["log_sensitivity"]).iter().zip(&nm).map(|(v, n)| v + (lamp(*n) / lamp(560.0)).log10()).collect();
        profile["data"]["log_sensitivity"] = lit.into();
        let twin = VirtualEntry { profile: profile.to_string().into(), ..entry.clone() };
        println!("{key}: red {:.3}, under its lamp {:.3}", red(&entry), red(&twin));
        assert!(red(&entry) < -0.08 && red(&twin) > -0.04, "{key}: red {:.3}, twin {:.3}", red(&entry), red(&twin));
    }
}
