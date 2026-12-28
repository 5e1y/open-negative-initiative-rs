//! Colour sauce on the window's shares and Hue bands on the print: whole on a new colour negative, none on another mode's
//! rest, on a black and white picture or in a measure; the GPU its reference. Each verdict has a twin.

mod common;
#[path = "paper/frames.rs"]
mod frames;

use common::{V4, graph, judge, mapped, noise, whole};
use frames::*;
use oni_graph::Image;
use oni_pipeline::{conversion, stages};
use oni_render::{ColourSauce, Finish, Shoulder, Shown, cpu};
use oni_settings::{ConversionMode, PipelineSettings};

/// `s` with both colour laws at `amount`.
fn coloured(s: PipelineSettings, amount: f32) -> PipelineSettings {
    let mut s = s;
    (s.print.colour_sauce, s.print.hue_bands) = (amount, amount);
    s
}

#[test]
fn a_new_colour_negative_takes_both_whole_and_every_other_rest_none() {
    for mode in ConversionMode::ALL {
        let k = conversion::stage47(&PipelineSettings::rest(mode, true));
        let whole = if mode == ConversionMode::Negative { 1.0 } else { 0.0 };
        assert_eq!((k.colour_sauce.amount, k.finish.bands), (whole, whole), "{mode:?}");
    }
    // A black and white picture takes none whatever it stores, nor does a measure upstream.
    let silver = conversion::stage47(&coloured(mono(), 1.0));
    assert_eq!((silver.colour_sauce, silver.finish.bands), (ColourSauce::NONE, 0.0));
    let mut measured = coloured(unpapered(digital()), 1.0);
    measured.print.bypassed = true;
    let k = conversion::stage47(&measured);
    assert!(k.shown == Shown::Shares && k.colour_sauce == ColourSauce::NONE && k.finish == Finish::NONE);
    // Twin: the same photo shown takes both.
    measured.print.bypassed = false;
    let k = conversion::stage47(&measured);
    assert!(k.colour_sauce != ColourSauce::NONE && k.finish.bands == 1.0);
}

#[test]
fn the_gpu_lays_colour_sauce_and_the_bands_as_their_reference_does() {
    let Some(mut g) = graph("the_gpu_lays_colour_sauce_and_the_bands_as_their_reference_does") else { return };
    let (w, h) = (48, 24);
    let mut pixels: Vec<V4> = noise(w, h, 7, -0.15, 1.4);
    pixels[..4].copy_from_slice(&[[0.5, 0.5, 0.5, 1.0], [0.9, 0.05, 0.1, 1.0], [0.3, 0.06, 0.05, 0.5], [0.9, 0.85, 0.05, 1.0]]);
    let source = g.upload(w, h, &pixels).unwrap();
    for amount in [0.3, 1.0] {
        let (k, twin) = (ColourSauce { amount }, ColourSauce { amount: amount - 0.1 });
        let out = whole(&mut g, &Image::new(&source).then(stages::colour_sauce(&k)));
        judge(&format!("Colour sauce {amount}"), &out, &mapped(&pixels, |p| cpu::colour_sauce(p, &k)), &mapped(&pixels, |p| cpu::colour_sauce(p, &twin)));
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
