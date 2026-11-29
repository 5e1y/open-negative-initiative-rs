//! Every paper's print, frozen to the bit on a ramp of scans across three frames and a lit one, so a change that only
//! removes what rests at zero moves nothing (`data/paper-rest-bits.txt`, `ONI_BLESS=1` writes it). Its twin has a move.

mod common;
#[path = "paper/frames.rs"]
mod frames;

use frames::*;
use oni_pipeline::conversion;
use oni_render::cpu;
use oni_settings::{PaperStock, PipelineSettings};

const GOLDEN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/paper-rest-bits.txt");

fn frames() -> Vec<(&'static str, PipelineSettings)> {
    let mut lit = prepared_negative();
    (lit.print.exposure, lit.print.contrast, lit.print.shadows) = (0.7, 0.3, -0.2);
    vec![("negative", prepared_negative()), ("digital", digital()), ("black and white", mono()), ("lit negative", lit)]
}

/// FNV-1a over the bits of `s`'s print of 33 scans from past its black to past its white, its channels apart.
fn print_hash(s: &PipelineSettings) -> u64 {
    let k = conversion::stage47(s);
    let w = s.levels.windows();
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for i in 0..=32 {
        let t = -0.1 + 1.2 * i as f32 / 32.0;
        let d: [f32; 3] = std::array::from_fn(|c| w[c].black + (t + 0.03 * c as f32) * (w[c].white - w[c].black));
        for v in cpu::stage47(scan_at(s, d), &k) {
            for b in v.to_bits().to_le_bytes() {
                h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
            }
        }
    }
    h
}

fn lines(f: impl Fn(&PipelineSettings) -> PipelineSettings) -> String {
    let mut out = String::new();
    for (label, s) in frames() {
        for p in PaperStock::all() {
            out += &format!("{label} on {}: {:016x}\n", p.name(), print_hash(&f(&PipelineSettings { print_paper: Some(p), ..s.clone() })));
        }
    }
    out
}

#[test]
fn every_papers_print_at_rest_is_the_one_frozen_to_the_bit() {
    let now = lines(|s| s.clone());
    if std::env::var_os("ONI_BLESS").is_some() {
        std::fs::write(GOLDEN, &now).unwrap();
    }
    let frozen = std::fs::read_to_string(GOLDEN).expect("the frozen prints");
    let apart: Vec<_> = now.lines().zip(frozen.lines()).filter(|(a, b)| a != b).collect();
    assert!(apart.is_empty() && now.lines().count() == frozen.lines().count(), "{apart:#?}");
    // Twin: a hundredth of a stop of Exposure moves every print.
    let moved = lines(|s| PipelineSettings { print: oni_settings::tone::Print { exposure: s.print.exposure + 0.01, ..s.print }, ..s.clone() });
    assert!(moved.lines().zip(frozen.lines()).all(|(a, b)| a != b), "twin: Exposure moved a print by nothing");
}
