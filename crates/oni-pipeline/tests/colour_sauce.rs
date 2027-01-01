//! Hue bands and Colour sauce on the window's shares: where each rests whole or on none, by mode and by paper; the GPU its
//! reference. Each verdict has a twin.

mod common;
#[path = "paper/frames.rs"]
mod frames;

use common::{V4, graph, judge, mapped, noise, whole};
use frames::*;
use oni_graph::Image;
use oni_pipeline::{conversion, stages};
use oni_render::{ColourSauce, Shoulder, Shown, cpu};
use oni_settings::{ConversionMode, PaperStock, PipelineSettings, VirtualStock};

/// `s` with both colour laws at `amount`.
fn coloured(s: PipelineSettings, amount: f32) -> PipelineSettings {
    let mut s = s;
    (s.print.colour_sauce, s.print.hue_bands) = (Some(amount), Some(amount));
    s
}

#[test]
fn a_colour_negative_and_a_digital_photo_take_both_whole_and_every_other_rest_none() {
    for mode in ConversionMode::ALL {
        let k = conversion::stage47(&PipelineSettings::rest(mode, true));
        let whole = if matches!(mode, ConversionMode::Negative | ConversionMode::Digital) { 1.0 } else { 0.0 };
        assert_eq!(k.colour_sauce, ColourSauce { amount: whole, bands: whole }, "{mode:?}");
    }
    // Whatever a digital photo's film and paper, both stay whole.
    let laid = |film: &str, paper: PaperStock| {
        let film = VirtualStock::of(film.to_string().leak());
        conversion::stage47(&PipelineSettings::rest(ConversionMode::Digital, true).picking(film).on_paper(Some(paper))).colour_sauce
    };
    for (film, paper) in [("kodak-portra-400", ENDURA), ("digital", PaperStock::ONI_DEFAULT), ("neutral", ENDURA)] {
        assert_eq!(laid(film, paper), ColourSauce { amount: 1.0, bands: 1.0 }, "{film}");
    }
    // Twin: a scan's sauce rests on none on that same paper.
    let scan = PipelineSettings::rest(ConversionMode::Negative, true).on_paper(Some(ENDURA));
    assert_eq!(conversion::stage47(&scan).colour_sauce, ColourSauce { amount: 0.0, bands: 1.0 });
    // A black and white picture takes none whatever it stores, nor does a measure upstream.
    let silver = conversion::stage47(&coloured(mono(), 1.0));
    assert_eq!(silver.colour_sauce, ColourSauce::NONE);
    let mut measured = coloured(unpapered(digital()), 1.0);
    measured.print.bypassed = true;
    let k = conversion::stage47(&measured);
    assert!(k.shown == Shown::Shares && k.colour_sauce == ColourSauce::NONE);
    // Twin: the same photo shown takes both.
    measured.print.bypassed = false;
    assert_eq!(conversion::stage47(&measured).colour_sauce, ColourSauce { amount: 1.0, bands: 1.0 });
}

#[test]
fn the_sauce_rests_on_none_where_its_paper_s_dyes_lay_the_vivid_colours_flat_and_follows_the_paper_picked() {
    let on = |p| PipelineSettings::rest(ConversionMode::Negative, true).on_paper(Some(p));
    let laid = |s: &PipelineSettings| conversion::stage47(s).colour_sauce;
    for p in PaperStock::all() {
        let s = on(p);
        // ONI's tones, and the Frontier SP-3000, judged with the sauce whole.
        let whole = p.key().starts_with("oni-") || p.key() == "fujifilm-frontier-sp-3000";
        assert_eq!(laid(&s), ColourSauce { amount: if whole { 1.0 } else { 0.0 }, bands: 1.0 }, "{p:?}");
        // The papers resting on none print a vivid red darker, at rest, than ONI Default does without the sauce.
        let mut bare = unpapered(s.clone()).on_paper(Some(PaperStock::ONI_DEFAULT));
        bare.print.colour_sauce = Some(0.0);
        let red = |s: &PipelineSettings| cpu::paper([1.0, 0.1, 0.1, 1.0], &conversion::stage47(s).paper().expect("a paper"))[0];
        assert!(whole || red(&s) < red(&bare), "{p:?}: {} {}", red(&s), red(&bare));
    }
    // A hand's amount stays on its paper, and another paper picked lays its own; the bands stay the hand's.
    let mut moved = coloured(on(PaperStock::ONI_DEFAULT), 0.4);
    moved.print.exposure = 0.5;
    let picked = moved.on_paper(Some(ENDURA));
    assert_eq!((laid(&picked), picked.print.exposure), (ColourSauce { amount: 0.0, bands: 0.4 }, 0.5));
    // Twin: the paper already in use picked again keeps the hand's.
    assert_eq!(laid(&moved.on_paper(Some(PaperStock::ONI_DEFAULT))).amount, 0.4);
}

#[test]
fn the_gpu_lays_colour_sauce_and_the_bands_as_their_reference_does() {
    let Some(mut g) = graph("the_gpu_lays_colour_sauce_and_the_bands_as_their_reference_does") else { return };
    let (w, h) = (48, 24);
    let mut pixels: Vec<V4> = noise(w, h, 7, -0.15, 1.4);
    pixels[..4].copy_from_slice(&[[0.5, 0.5, 0.5, 1.0], [0.9, 0.05, 0.1, 1.0], [0.3, 0.06, 0.05, 0.5], [0.9, 0.85, 0.05, 1.0]]);
    let source = g.upload(w, h, &pixels).unwrap();
    for (amount, bands) in [(0.3, 0.0), (0.0, 1.0), (0.5, 0.4), (1.0, 1.0)] {
        let (k, twin) = (ColourSauce { amount, bands }, ColourSauce { amount: (amount - 0.1f32).max(0.1), bands: (bands - 0.1f32).max(0.1) });
        let out = whole(&mut g, &Image::new(&source).then(stages::colour_sauce(&k)));
        judge(&format!("Colour sauce {amount}, bands {bands}"), &out, &mapped(&pixels, |p| cpu::colour_sauce(p, &k)), &mapped(&pixels, |p| cpu::colour_sauce(p, &twin)));
    }
    // In the chain, with Secret Sauce past it, on the inversion and on a paper.
    for s in [unpapered(prepared_negative()), endura(prepared_negative())] {
        let mut s = coloured(s, 1.0);
        s.print.shoulder = 20.0;
        let scans: Vec<V4> = pixels.iter().map(|p| scan_at(&s, [0, 1, 2].map(|c| 0.5 + 1.2 * p[c]))).collect();
        let film = g.upload(w, h, &scans).unwrap();
        let k = conversion::stage47(&s);
        assert!(k.shoulder != Shoulder::NONE);
        let twin = conversion::stage47(&coloured(s, 0.8));
        let out = whole(&mut g, &stages::converted(Image::new(&film), &k));
        judge("the colour laws in the chain", &out, &mapped(&scans, |p| cpu::stage47(p, &k)), &mapped(&scans, |p| cpu::stage47(p, &twin)));
    }
}
