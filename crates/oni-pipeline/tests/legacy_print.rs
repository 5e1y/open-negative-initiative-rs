//! Format 46 keeps every look: each Scanner-face case and corpus sidecar prints within a ΔE of `legacy_print/cpu_prints.json`
//! on the CPU (stage 4-7 and the look) and to the bit of `legacy_print/fingerprints.json` on Metal (the whole chain): format
//! 45's look on format 66's unmixed data-sheet dyes, Lighting and Saturation at rest or moving the negative. A photo Pro
//! rendered, which the file names with no fingerprint, takes no legacy print and renders as this build lays its settings.

use oni_graph::Graph;
use oni_pipeline::{Inputs, Pipeline, Request, conversion, frontier_look, oni_look, scanner};
use oni_render::{ScannerEncode, ScannerOutput, cpu};
use oni_settings::{LegacyMachine, PipelineSettings};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const W: u32 = 96;
const H: u32 = 24;

/// A negative's transmittances: a density ramp over its orange mask, in six tinted bands.
fn scene() -> Vec<[f32; 4]> {
    let tints = [[0.0, 0.0, 0.0], [0.25, 0.05, -0.1], [-0.15, 0.1, 0.3], [0.1, -0.2, 0.05], [0.3, 0.3, 0.3], [-0.1, -0.1, -0.2]];
    let base = [0.24f32, 0.62, 0.92];
    (0..H)
        .flat_map(|y| (0..W).map(move |x| (x, y)))
        .map(|(x, y)| {
            let d = 2.2 * x as f32 / (W - 1) as f32;
            let t = tints[(y / 4) as usize];
            let c = |i: usize| 10f32.powf(-(base[i] + d * [0.62, 0.66, 0.7][i] + t[i]));
            [c(0), c(1), c(2), 1.0]
        })
        .collect()
}

/// FNV-1a over every output's bits.
fn fingerprint(px: &[[f32; 4]]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for v in px.iter().flatten() {
        for b in v.to_bits().to_le_bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    format!("{h:016x}")
}

/// A print's pixels a check compares: every fourth of each tinted band's first row.
fn sampled(px: &[[f32; 4]]) -> Vec<[f32; 3]> {
    (0..H).step_by(4).flat_map(|y| (0..W).step_by(4).map(move |x| px[(y * W + x) as usize])).map(|p| [p[0], p[1], p[2]]).collect()
}

/// CIE 1976 ΔE between two sRGB-coded colours, read through D65 Lab.
fn delta_e(a: [f32; 3], b: [f32; 3]) -> f32 {
    let lab = |c: [f32; 3]| {
        let l = c.map(|v| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) });
        let xyz = [
            (0.4124 * l[0] + 0.3576 * l[1] + 0.1805 * l[2]) / 0.95047,
            0.2126 * l[0] + 0.7152 * l[1] + 0.0722 * l[2],
            (0.0193 * l[0] + 0.1192 * l[1] + 0.9505 * l[2]) / 1.08883,
        ];
        let f = xyz.map(|t| if t > 0.008856 { t.cbrt() } else { 7.787 * t + 16.0 / 116.0 });
        [116.0 * f[1] - 16.0, 500.0 * (f[0] - f[1]), 200.0 * (f[1] - f[2])]
    };
    let (p, q) = (lab(a), lab(b));
    ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt()
}

/// The largest a print may stray from its kept one: a tenth of the ΔE an eye tells apart side by side, so a platform's
/// own rounding of the same arithmetic passes and any change of look does not.
const MAX_DELTA_E: f32 = 0.1;

/// The prints `legacy_print/cpu_prints.json` keeps, by document.
fn kept_prints() -> BTreeMap<String, Vec<[f32; 3]>> {
    serde_json::from_slice(&std::fs::read(here().join("legacy_print/cpu_prints.json")).unwrap()).unwrap()
}

fn strays(got: &[[f32; 3]], kept: &[[f32; 3]]) -> f32 {
    assert_eq!(got.len(), kept.len());
    got.iter().zip(kept).map(|(a, b)| delta_e(*a, *b)).fold(0.0, f32::max)
}

/// The scene through stage 4-7 and the legacy print's look on the CPU, as the Scanner face laid them.
fn cpu_print(px: &[[f32; 4]], s: &PipelineSettings) -> Vec<[f32; 4]> {
    let laid = scanner::on_legacy_print(s);
    let k = conversion::stage47(laid.as_ref().unwrap_or(s));
    let m = &*scanner::MACHINE;
    px.iter()
        .map(|p| {
            let out = cpu::stage47(*p, &k);
            let Some(legacy) = s.legacy() else { return out };
            let frontier = legacy.machine == LegacyMachine::Frontier;
            let code = cpu::scanner_encode(out, &ScannerEncode { root: if frontier { 1.0 } else { oni_look::ROOT } });
            let looked = cpu::color_cube(code, if frontier { &frontier_look::CUBE } else { &oni_look::CUBE });
            let (warmth, share) = m.warmth(legacy.w).map_or((looked, 0.0), |(cube, share)| (cpu::color_cube(looked, cube), share));
            cpu::scanner_output(looked, warmth, &ScannerOutput { warmth_share: share, lift: scanner::LIFT })
        })
        .collect()
}

fn here() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

/// Every document the fixture names, as stored, and its two fingerprints of format 45 where the Scanner face rendered it.
fn documents() -> Vec<(String, Vec<u8>, Option<[String; 2]>)> {
    let text = std::fs::read(here().join("legacy_print/fingerprints.json")).unwrap();
    let kept: BTreeMap<String, Option<[String; 2]>> = serde_json::from_slice(&text).unwrap();
    let corpus = here().join("../../oni-settings/tests/corpus");
    kept.into_iter()
        .map(|(name, prints)| {
            let path = match name.strip_prefix("corpus/") {
                Some(rest) => corpus.join(rest),
                None => here().join("legacy_print").join(format!("{name}.json")),
            };
            (name, std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())), prints)
        })
        .collect()
}

fn read(bytes: &[u8]) -> PipelineSettings {
    oni_settings::migrate::document(bytes).unwrap().document.settings
}

/// The document as if it named `face`, every other field as stored.
fn on_face(bytes: &[u8], face: &str) -> PipelineSettings {
    let mut v: Value = serde_json::from_slice(bytes).unwrap();
    v["settings"]["face"] = Value::from(face);
    read(&serde_json::to_vec(&v).unwrap())
}

#[test]
fn every_photo_prints_its_machine_s_look_as_format_45_did_on_the_cpu() {
    let (mut scanned, mut pro, mut moved) = (0, 0, Vec::new());
    // The kept prints written again from this build: the arithmetic of a change of look, never of a platform.
    let writing = std::env::var_os("ONI_LEGACY_PRINTS_WRITE").is_some();
    let (mut kept, mut written) = (if writing { BTreeMap::new() } else { kept_prints() }, BTreeMap::new());
    for (name, bytes, prints) in documents() {
        let s = read(&bytes);
        let print = |t: &PipelineSettings| sampled(&cpu_print(&scene(), t));
        let stored: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(stored["settings"]["face"] == "scanner", prints.is_some(), "{name}: a fingerprint for a Scanner photo alone");
        if prints.is_some() {
            if writing {
                written.insert(name.clone(), print(&s));
                kept.insert(name.clone(), print(&s));
            }
            let want = kept.get(&name).unwrap_or_else(|| panic!("{name}: no print kept"));
            let stray = strays(&print(&s), want);
            if stray > MAX_DELTA_E {
                moved.push(format!("{name}: ΔE {stray:.3}"));
            }
            // Twins: half a percent of red strays past the bound, as a photo the Scanner face rendered read as Pro's or migrated
            // without its legacy print does.
            let nudged: Vec<[f32; 3]> = want.iter().map(|p| [p[0] + 0.005, p[1], p[2]]).collect();
            assert!(strays(&nudged, want) > MAX_DELTA_E, "{name}: half a percent of red is seen");
            scanned += 1;
            assert!(strays(&print(&on_face(&bytes, "pro")), want) > MAX_DELTA_E, "{name} read as Pro's");
            if s.legacy_print.is_some() {
                assert!(strays(&print(&PipelineSettings { legacy_print: None, ..s.clone() }), want) > MAX_DELTA_E, "{name} without its legacy print");
            }
        } else {
            // A photo Pro rendered takes no legacy print; twin: its Scanner settings taken instead, it moves.
            pro += 1;
            assert!(s.legacy().is_none(), "{name} takes a legacy print");
            assert_ne!(print(&on_face(&bytes, "scanner")), print(&s), "{name} read as the Scanner's");
        }
    }
    if writing {
        let lines: Vec<String> = written.iter().map(|(n, px)| format!("  {}: {}", serde_json::to_string(n).unwrap(), serde_json::to_string(px).unwrap())).collect();
        std::fs::write(here().join("legacy_print/cpu_prints.json"), format!("{{\n{}\n}}\n", lines.join(",\n"))).unwrap();
    }
    assert!(moved.is_empty(), "moved on the CPU: {moved:#?}");
    println!("{scanned} photos the Scanner face rendered and {pro} Pro rendered print within ΔE {MAX_DELTA_E}");
    assert!(scanned >= 18 && pro >= 20, "{scanned} {pro}");
}

/// A slide the Scanner face printed opens on ONI Flat, its legacy print left as every slide's print is (owner's call),
/// and renders finite.
#[test]
fn a_slide_the_scanner_face_printed_opens_on_oni_flat() {
    let opened = |name: &str| read(&std::fs::read(here().join(format!("legacy_print/cases/{name}.json"))).unwrap());
    let slide = opened("oni-slide");
    assert!(slide.legacy_print.is_none() && slide.print_paper.is_none() && slide.shows_inversion());
    assert!(cpu_print(&scene(), &slide).iter().flatten().all(|v| v.is_finite()));
    // Twin: a negative the Scanner face printed keeps its legacy print.
    let negative = opened("oni-negative");
    assert!(negative.legacy_print.is_some() && !negative.shows_inversion());
}

/// The whole chain on the GPU, bit for bit, where the fixture's bits were drawn: Metal on Apple silicon. A float's last
/// bit differs from one driver to the next, so elsewhere the CPU fold above stands alone.
#[test]
fn every_photo_renders_whole_as_format_45_did_on_the_gpu() {
    if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        return println!("SKIPPED every_photo_renders_whole_as_format_45_did_on_the_gpu: its bits are Metal's on Apple silicon");
    }
    let Ok(mut g) = Graph::new() else { return println!("SKIPPED every_photo_renders_whole_as_format_45_did_on_the_gpu: no GPU") };
    let source = g.upload(W, H, &scene()).unwrap();
    let mut render = |s: &PipelineSettings| {
        let image = Pipeline::new().image(&mut g, &source, s, &Request::default(), &Inputs::default()).unwrap();
        fingerprint(&g.render(&image, image.extent(), None).unwrap())
    };
    let mut moved = Vec::new();
    for (name, bytes, [want, _]) in documents().into_iter().filter_map(|(n, b, p)| Some((n, b, p?))) {
        let s = read(&bytes);
        if render(&s) != want {
            moved.push(format!("{name}: {} for {want}", render(&s)));
        }
        // Twin: off its legacy print, laid no more, a Scanner photo moves.
        if let Some(l) = s.legacy_print {
            assert_ne!(render(&PipelineSettings { legacy_print: Some(oni_settings::LegacyPrint { laid: false, ..l }), ..s.clone() }), want, "{name}");
        }
    }
    assert!(moved.is_empty(), "moved on the GPU: {moved:#?}");
}
