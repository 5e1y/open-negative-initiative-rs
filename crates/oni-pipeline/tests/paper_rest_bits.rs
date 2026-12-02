//! Every paper's print, frozen on a ramp of scans across three frames and a lit one, within `TOLERANCE`, so a change that
//! only removes what rests at zero moves nothing (`data/paper-rest-bits.txt`, `ONI_BLESS=1` writes it). Its twin has a move.

mod common;
#[path = "paper/frames.rs"]
mod frames;

use frames::*;
use oni_pipeline::conversion;
use oni_render::cpu;
use oni_settings::{PaperStock, PipelineSettings};

const GOLDEN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/paper-rest-bits.txt");
/// How far a print may lie from the frozen one: a platform's libm differs in its last bit (about 1e-7 of light), a change
/// of look by far more.
const TOLERANCE: f32 = 1e-5;

fn frames() -> Vec<(&'static str, PipelineSettings)> {
    let mut lit = prepared_negative();
    (lit.print.exposure, lit.print.contrast, lit.print.shadows) = (0.7, 0.3, -0.2);
    vec![("negative", prepared_negative()), ("digital", digital()), ("black and white", mono()), ("lit negative", lit)]
}

/// `s`'s print of 33 scans from past its black to past its white, its channels apart, alpha left out.
fn print_of(s: &PipelineSettings) -> Vec<f32> {
    let k = conversion::stage47(s);
    let w = s.levels.windows();
    (0..=32)
        .flat_map(|i| {
            let t = -0.1 + 1.2 * i as f32 / 32.0;
            let d: [f32; 3] = std::array::from_fn(|c| w[c].black + (t + 0.03 * c as f32) * (w[c].white - w[c].black));
            let p = cpu::stage47(scan_at(s, d), &k);
            [p[0], p[1], p[2]]
        })
        .collect()
}

/// Each frame on each paper it is offered, its label and its print.
fn prints(f: impl Fn(&PipelineSettings) -> PipelineSettings) -> Vec<(String, Vec<f32>)> {
    let mut out = Vec::new();
    for (label, s) in frames() {
        for p in PaperStock::all().into_iter().filter(|p| s.offers(Some(*p))) {
            out.push((format!("{label} on {}", p.name()), print_of(&f(&PipelineSettings { print_paper: Some(p), ..s.clone() }))));
        }
    }
    out
}

/// The frozen prints, a line each: its label, a colon, its values.
fn frozen() -> Vec<(String, Vec<f32>)> {
    let text = std::fs::read_to_string(GOLDEN).expect("the frozen prints");
    text.lines()
        .map(|l| {
            let (label, values) = l.split_once(": ").expect("a label and its values");
            (label.to_string(), values.split(' ').map(|v| v.parse().expect("a value")).collect())
        })
        .collect()
}

/// The labels of the prints in `now` further than `TOLERANCE` from `want` anywhere, or missing from it.
fn apart(now: &[(String, Vec<f32>)], want: &[(String, Vec<f32>)]) -> Vec<String> {
    now.iter()
        .filter(|(label, p)| {
            want.iter().find(|(l, _)| l == label).is_none_or(|(_, w)| w.len() != p.len() || p.iter().zip(w).any(|(a, b)| (a - b).abs() > TOLERANCE))
        })
        .map(|(label, _)| label.clone())
        .collect()
}

#[test]
fn every_papers_print_at_rest_is_the_one_frozen_to_the_bit() {
    let now = prints(|s| s.clone());
    if std::env::var_os("ONI_BLESS").is_some() {
        let lines: Vec<String> = now.iter().map(|(l, p)| format!("{l}: {}", p.iter().map(|v| format!("{v:e}")).collect::<Vec<_>>().join(" "))).collect();
        std::fs::write(GOLDEN, lines.join("\n") + "\n").unwrap();
    }
    let want = frozen();
    let off = apart(&now, &want);
    assert!(off.is_empty() && now.len() == want.len(), "{off:#?}");
    // Twin: a hundredth of a stop of Exposure moves every print past the tolerance.
    let moved = prints(|s| PipelineSettings { print: oni_settings::tone::Print { exposure: s.print.exposure + 0.01, ..s.print }, ..s.clone() });
    assert_eq!(apart(&moved, &want).len(), want.len(), "twin: Exposure moved a print by no more than the tolerance");
}
