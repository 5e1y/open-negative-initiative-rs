//! Secret Sauce lies on the window's shares, between Lighting and what shows them, the pure inversion or a paper; a
//! legacy print's curve and a measure upstream take none; at rest it lays no pass; the GPU its reference. Each verdict
//! has a twin.

mod common;
#[path = "paper/frames.rs"]
mod frames;

use common::{V4, graph, judge, mapped, noise, whole};
use frames::*;
use oni_graph::Image;
use oni_pipeline::{conversion, stages};
use oni_render::{Shoulder, Shown, cpu};
use oni_settings::{LegacyPrint, PipelineSettings};

/// `s` with Secret Sauce at `g`.
fn shouldered(s: PipelineSettings, g: f32) -> PipelineSettings {
    let mut s = s;
    s.print.shoulder = g;
    s
}

#[test]
fn secret_sauce_bends_the_shares_the_inversion_and_a_paper_show_and_no_legacy_curve() {
    for s in [unpapered(digital()), endura(digital()), unpapered(prepared_negative()), mono()] {
        let k = conversion::stage47(&shouldered(s.clone(), 25.0));
        assert!(matches!(k.shown, Shown::Inversion | Shown::Paper(_)) && k.shoulder == Shoulder { amount: 25.0 }, "{:?}", k.shown);
        // The pixel's shares, Lighting at rest, bent before the inversion or the paper reads them.
        let pixel = grey_scan(&s);
        let shares = cpu::windowed(pixel, &k);
        let shown = |t: V4| match k.shown {
            Shown::Paper(p) => cpu::paper(t, &p),
            _ => cpu::inversion(t),
        };
        let bent = cpu::shoulder([shares[0], shares[1], shares[2], pixel[3]], &k.shoulder);
        let want = cpu::finish(shown(bent), &k.finish);
        assert_eq!(cpu::stage47(pixel, &k), want);
        // Twin: the same curve laid on the light the shares show is another print.
        let after = cpu::finish(cpu::shoulder(shown([shares[0], shares[1], shares[2], pixel[3]]), &k.shoulder), &k.finish);
        assert!((0..3).any(|c| (after[c] - want[c]).abs() > 1e-3), "{after:?} {want:?}");
    }
    // A legacy print keeps its own curve, a measure upstream reads the shares as they are: neither takes any.
    let legacy = PipelineSettings { legacy_print: Some(LegacyPrint::default()), ..shouldered(unpapered(prepared_negative()), 25.0) };
    let mut measured = shouldered(unpapered(digital()), 25.0);
    measured.print.bypassed = true;
    for s in [legacy, measured] {
        let k = conversion::stage47(&s);
        assert!(k.shown == Shown::Curve && k.shoulder == Shoulder::NONE, "{:?}", k.shown);
    }
}

#[test]
fn at_rest_secret_sauce_lays_nothing_and_its_kernel_keeps_every_bit() {
    for s in [unpapered(digital()), endura(digital()), unpapered(prepared_negative())] {
        assert_eq!(conversion::stage47(&s).shoulder, Shoulder::NONE);
        // Twin: the least move names it.
        assert_eq!(conversion::stage47(&shouldered(s, -0.5)).shoulder, Shoulder { amount: -0.5 });
    }
    let Some(mut g) = graph("at_rest_secret_sauce_lays_nothing_and_its_kernel_keeps_every_bit") else { return };
    let (w, h) = (32, 8);
    let pixels = noise(w, h, 11, -0.2, 1.4);
    let source = g.upload(w, h, &pixels).unwrap();
    let bits = |p: &[V4]| p.iter().map(|v| v.map(f32::to_bits)).collect::<Vec<_>>();
    let kept = whole(&mut g, &Image::new(&source).then(stages::shoulder(&Shoulder::NONE)));
    assert_eq!(bits(&kept), bits(&pixels));
    let moved = whole(&mut g, &Image::new(&source).then(stages::shoulder(&Shoulder { amount: 0.01 })));
    assert!(bits(&moved) != bits(&pixels));
}

#[test]
fn the_gpu_lays_secret_sauce_as_its_reference_does() {
    let Some(mut g) = graph("the_gpu_lays_secret_sauce_as_its_reference_does") else { return };
    let (w, h) = (48, 24);
    let mut pixels: Vec<V4> = noise(w, h, 5, -0.15, 1.4);
    pixels[..4].copy_from_slice(&[[0.0, 0.0, 0.0, 1.0], [1.0, 1.0, 1.0, 1.0], [0.1, 0.2, 0.5, 0.5], [0.15, 0.52, 0.54, 1.0]]);
    let source = g.upload(w, h, &pixels).unwrap();
    for amount in [-50.0, -12.5, -0.4, 0.7, 25.0, 50.0] {
        let (k, twin) = (Shoulder { amount }, Shoulder { amount: amount - 3.0 });
        let out = whole(&mut g, &Image::new(&source).then(stages::shoulder(&k)));
        judge(&format!("Secret Sauce {amount}"), &out, &mapped(&pixels, |p| cpu::shoulder(p, &k)), &mapped(&pixels, |p| cpu::shoulder(p, &twin)));
    }
    // In the chain, between the windows and the inversion or the paper, as the reference lays it.
    for s in [unpapered(prepared_negative()), endura(prepared_negative())] {
        let scans: Vec<V4> = pixels.iter().map(|p| scan_at(&s, [0, 1, 2].map(|c| 0.5 + 1.2 * p[c]))).collect();
        let film = g.upload(w, h, &scans).unwrap();
        let (k, twin) = (conversion::stage47(&shouldered(s.clone(), 40.0)), conversion::stage47(&shouldered(s, 30.0)));
        let out = whole(&mut g, &stages::converted(Image::new(&film), &k));
        judge("Secret Sauce in the chain", &out, &mapped(&scans, |p| cpu::stage47(p, &k)), &mapped(&scans, |p| cpu::stage47(p, &twin)));
    }
}
