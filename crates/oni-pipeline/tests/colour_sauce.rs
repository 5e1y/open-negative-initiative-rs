//! Hue bands and Colour sauce on the window's shares: whole at rest on every paper but ONI Default, none off a paper, a hand's kept;
//! the GPU its reference. Each verdict has a twin.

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
fn both_rest_whole_on_every_paper_but_oni_default_and_a_hand_s_stay_whatever_paper_is_picked() {
    let laid = |s: &PipelineSettings| conversion::stage47(s).colour_sauce;
    for mode in ConversionMode::ALL {
        let s = PipelineSettings::rest(mode, true);
        for paper in PaperStock::all().into_iter().map(Some).chain([None]) {
            let colour = matches!(mode, ConversionMode::Digital | ConversionMode::Negative);
            let own = if colour && paper.is_some_and(|p| p != PaperStock::ONI_DEFAULT) { ColourSauce { amount: 1.0, bands: 1.0 } } else { ColourSauce::NONE };
            assert_eq!(laid(&s.on_paper(paper)), own, "{mode:?} {paper:?}");
            // Stored at its rest by a reset, a law follows the next paper.
            let next = Some(PaperStock::ONI_DEFAULT).filter(|d| paper != Some(*d));
            let reset = coloured(s.on_paper(paper), own.amount);
            assert_eq!(laid(&reset.on_paper(next)), ColourSauce::NONE, "{mode:?} {paper:?}");
        }
    }
    for film in ["kodak-portra-400", "digital", "neutral"] {
        let film = VirtualStock::of(film.to_string().leak());
        assert_eq!(laid(&PipelineSettings::rest(ConversionMode::Digital, true).picking(film)), ColourSauce::NONE, "{film:?}");
    }
    // Twin: laid by a hand, both show, and stay on another paper.
    let moved = coloured(PipelineSettings::rest(ConversionMode::Negative, true).on_paper(Some(PaperStock::ONI_DEFAULT)), 0.4);
    assert_eq!(laid(&moved), ColourSauce { amount: 0.4, bands: 0.4 });
    assert_eq!(laid(&moved.on_paper(Some(ENDURA))), ColourSauce { amount: 0.4, bands: 0.4 });
    // A black and white picture takes none whatever it stores, nor does a measure upstream.
    assert_eq!(laid(&coloured(mono(), 1.0)), ColourSauce::NONE);
    let mut measured = coloured(unpapered(digital()), 1.0);
    measured.print.bypassed = true;
    let k = conversion::stage47(&measured);
    assert!(k.shown == Shown::Shares && k.colour_sauce == ColourSauce::NONE);
    // Twin: the same photo shown takes both.
    measured.print.bypassed = false;
    assert_eq!(laid(&measured), ColourSauce { amount: 1.0, bands: 1.0 });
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
