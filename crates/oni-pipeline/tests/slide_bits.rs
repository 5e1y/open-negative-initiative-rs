//! A scanned slide prints as `slide_bits.json` keeps it, on every pipe a slide takes: to the bit on Apple silicon, within
//! a float's last bits elsewhere, as another platform's libm rounds them (owner's call: the slides read so are validated).

mod common;

use common::{V4, noise};
use oni_pipeline::conversion;
use oni_render::cpu;
use oni_settings::{ConversionMode, PaperStock, PipelineSettings};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Every pipe a scanned slide takes: at rest and prepared on ONI Flat, Lighting moved, on a paper, its colours compressed,
/// under Secret Sauce.
fn pipes() -> Vec<(&'static str, PipelineSettings)> {
    let mut prepared = PipelineSettings::rest(ConversionMode::Positive, true);
    for l in [&mut prepared.levels.red, &mut prepared.levels.green, &mut prepared.levels.blue] {
        l.black = 0.222;
    }
    let mut lit = prepared.clone();
    (lit.print.exposure, lit.print.contrast, lit.print.shadows, lit.print.highlights) = (0.7, 0.3, 0.2, -0.1);
    lit.print.set_filters([0.2, -0.1, 0.05]);
    let mut compressed = prepared.clone();
    compressed.print.colour_compression = Some(2.5);
    let mut sauce = prepared.clone();
    sauce.print.shoulder = 30.0;
    vec![
        ("at rest", PipelineSettings::rest(ConversionMode::Positive, true)),
        ("prepared", prepared.clone()),
        ("lit", lit),
        ("on Endura Premier", PipelineSettings { print_paper: Some(PaperStock::of("kodak-endura-premier")), ..prepared }),
        ("compressed", compressed),
        ("Secret Sauce", sauce),
    ]
}

/// A slide's scan: its densest under the noise, its backlight and past it, then noise over the whole window.
fn scan() -> Vec<V4> {
    let edges = [[0.0, 0.0, 0.0, 1.0], [-0.01, 0.002, 0.3, 1.0], [1.0, 1.0, 1.0, 1.0], [1.2, 0.9, 0.05, 1.0]];
    edges.into_iter().chain(noise(8, 8, 5, -0.005, 1.0)).collect()
}

fn printed(s: &PipelineSettings) -> Vec<[f32; 3]> {
    let k = conversion::stage47(s);
    scan().into_iter().map(|p| cpu::stage47(p, &k)).map(|p| [p[0], p[1], p[2]]).collect()
}

fn kept_at() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/slide_bits.json")
}

/// Whether `got` is `kept`: every bit on Apple silicon, within a float's last bits elsewhere.
fn same(got: &[[f32; 3]], kept: &[[f32; 3]]) -> bool {
    let exact = cfg!(all(target_os = "macos", target_arch = "aarch64"));
    got.len() == kept.len()
        && got.iter().flatten().zip(kept.iter().flatten()).all(|(a, b)| if exact { a.to_bits() == b.to_bits() } else { (a - b).abs() <= 1e-6 * (1.0 + b.abs()) })
}

#[test]
fn a_scanned_slide_prints_as_it_was_validated_on_every_pipe() {
    let got: BTreeMap<&str, Vec<[f32; 3]>> = pipes().iter().map(|(label, s)| (*label, printed(s))).collect();
    // `ONI_SLIDE_BITS_WRITE=1` keeps this build's prints, a change of a slide's render meant.
    if std::env::var_os("ONI_SLIDE_BITS_WRITE").is_some() {
        std::fs::write(kept_at(), serde_json::to_string_pretty(&got).unwrap() + "\n").unwrap();
    }
    let kept: BTreeMap<String, Vec<[f32; 3]>> = serde_json::from_slice(&std::fs::read(kept_at()).unwrap()).unwrap();
    assert_eq!(kept.len(), got.len(), "every pipe kept");
    for (label, prints) in &got {
        assert!(same(prints, &kept[*label]), "{label}: a scanned slide's print moved");
    }
    // Twin: a hundredth of a stop of Exposure on a prepared slide is seen.
    let (_, mut nudged) = pipes().into_iter().nth(1).unwrap();
    nudged.print.exposure += 0.01;
    assert!(!same(&printed(&nudged), &kept["prepared"]));
}
