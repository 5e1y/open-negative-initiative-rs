//! The print's finish past the paper or the pure inversion, and its ends past the output clip: with no paper at rest they
//! lay nothing, to the bit; each paper rests on the compression its file bakes and on pure ends, its marks the black and
//! the white its own print lays; the sliders act with or without a paper; a tone the clip flattened stays flat, lifted
//! whole; the GPU its reference. Each verdict has a twin.

mod common;
#[path = "paper/frames.rs"]
mod frames;

use common::{V4, graph, judge, mapped, noise, whole};
use frames::*;
use oni_graph::Image;
use oni_pipeline::{Inputs, Pipeline, Request, conversion, paper, stages};
use oni_render::{Ends, Finish, cpu};
use oni_settings::{ConversionMode, PaperStock, PipelineSettings};

#[test]
fn with_no_paper_at_rest_the_finish_lays_nothing_and_its_sliders_still_act() {
    let s = unpapered(digital());
    let k = conversion::stage47(&s);
    assert_eq!((k.finish, paper::ends(&s)), (Finish::NONE, Ends::PURE));
    let mut lifted = s.clone();
    (lifted.print.colour_compression, lifted.print.black_lift, lifted.print.white_lift) = (Some(1.0), 0.02, 0.1);
    let (f, e) = (conversion::stage47(&lifted).finish, paper::ends(&lifted));
    assert_eq!((f.compression, e.black, e.white), (1.0, [0.02; 3], [0.9; 3]), "neutral, on the rails' own units");
    // Twin: the inversion's pixels move under them.
    let pixel = [0.2, 0.5, 0.8, 1.0];
    assert!(cpu::output_ended(cpu::stage47(pixel, &conversion::stage47(&lifted)), &e) != cpu::output_clip(cpu::stage47(pixel, &k)));
}

#[test]
fn every_paper_rests_on_its_files_finish_its_ends_the_light_its_print_lays() {
    for p in PaperStock::all() {
        let s = PipelineSettings { print_paper: Some(p), ..digital() };
        let (k, rests) = (conversion::stage47(&s), p.rests().expect("every shipped paper bakes its rests"));
        // At rest, its compression and pure ends; on its marks, its own black and white.
        assert_eq!((k.finish.compression, paper::ends(&s)), (rests.compression, Ends::PURE), "{p:?}");
        let own = paper::ends(&own_ends(s.clone()));
        let off = (0..3).map(|c| (own.black[c] - rests.black[c]).abs().max((own.white[c] - rests.white[c]).abs())).fold(0.0f32, f32::max);
        // The baked white is the light the paper lays on the window's white, as the pipeline prints it.
        let white = k.paper().unwrap().white;
        let printed = (0..3).map(|c| (white[c] - rests.white[c]).abs()).fold(0.0f32, f32::max);
        println!("{}: compression {:.3}, black {:?}, white {:?}; its print's white within {printed:.1e}", p.name(), rests.compression, rests.black, rests.white);
        assert!(off < 1e-6 && printed < 1e-4, "{p:?}: {off} {printed}");
        // Twin: the lifts moved write their finish, and another paper picked keeps them, its compression its own.
        let mut moved = s.clone();
        moved.print.black_lift = 0.04;
        assert!(paper::ends(&moved).black != Ends::PURE.black);
        let other = PaperStock::all().into_iter().find(|q| *q != p).unwrap();
        let picked = moved.on_paper(Some(other));
        assert_eq!((picked.print.black_lift, picked.print.colour_compression), (0.04, None));
    }
}

#[test]
fn the_gpu_lays_the_finish_as_its_reference_does() {
    let Some(mut g) = graph("the_gpu_lays_the_finish_as_its_reference_does") else { return };
    let (w, h) = (32, 16);
    let mut pixels: Vec<V4> = noise(w, h, 5, -0.05, 1.3);
    pixels[..3].copy_from_slice(&[[0.0, 0.0, 0.0, 1.0], [1.0, 1.0, 1.0, 1.0], [0.9, 0.02, 0.05, 0.5]]);
    let source = g.upload(w, h, &pixels).unwrap();
    for f in [Finish { compression: 0.27 }, Finish { compression: 2.5 }] {
        let out = whole(&mut g, &Image::new(&source).then(stages::finish(&f)));
        let twin = Finish { compression: f.compression + 0.2 };
        judge(&format!("finish {f:?}"), &out, &mapped(&pixels, |p| cpu::finish(p, &f)), &mapped(&pixels, |p| cpu::finish(p, &twin)));
    }
    let e = Ends { black: [0.004, 0.005, 0.005], white: [0.71, 0.72, 0.76] };
    let out = whole(&mut g, &Image::new(&source).then(stages::output_ended(&e)));
    let twin = Ends { black: [0.01; 3], ..e };
    judge("the ends past the clip", &out, &mapped(&pixels, |p| cpu::output_ended(p, &e)), &mapped(&pixels, |p| cpu::output_ended(p, &twin)));
}

#[test]
fn a_tone_the_windows_crush_stays_flat_under_the_lifts_lifted_or_lowered_whole() {
    let Some(mut g) = graph("a_tone_the_windows_crush_stays_flat_under_the_lifts_lifted_or_lowered_whole") else { return };
    // Black point and White point crush the inversion's ends; the lifts at their rails' far ends.
    let mut s = unpapered(prepared_negative());
    (s.print.black_point, s.print.white_point, s.print.black_lift, s.print.white_lift) = (0.08, 0.08, 0.01, 0.3);
    let s = s.per_pixel_only();
    let k = conversion::stage47(&s);
    // Two shadows and two lights the points crushed, then a mid tone, read off the window from the bare film.
    let (bare, span) = (paper::film_ends(&s).0, paper::anchors(&s)[1]);
    let at = |share: f32| scan_at(&s, std::array::from_fn(|c| bare[c] + share * span[c]));
    let lights: Vec<V4> = [0.0, 0.03, 0.97, 1.0, 0.5].map(at).to_vec();
    let shown: Vec<V4> = lights.iter().map(|p| cpu::stage47(*p, &k)).collect();
    assert!(shown[0][1] < 0.0 && shown[1][1] < 0.0 && shown[2][1] > 1.0 && shown[3][1] > 1.0 && shown[0][1] != shown[1][1], "{shown:?}");
    let source = g.upload(lights.len() as u32, 1, &lights).unwrap();
    let out = Pipeline::new().render(&mut g, &source, &s, &Request::default(), &Inputs::default(), None).unwrap().1;
    let e = paper::ends(&s);
    println!("crushed: {:?} {:?}, burnt: {:?} {:?}, the ends {e:?}", out[0], out[1], out[2], out[3]);
    assert!((0..3).all(|c| out[0][c] == out[1][c] && (out[0][c] - e.black[c]).abs() < 1e-6), "the crushed black lifted whole");
    assert!((0..3).all(|c| out[2][c] == out[3][c] && (out[2][c] - e.white[c]).abs() < 1e-6), "the burnt white lowered whole");
    // Twin: the lifts laid before the clip tell the crushed tones apart.
    let before = |v: V4| cpu::output_clip([0, 1, 2, 3].map(|c| if c < 3 { e.black[c] + v[c] * (e.white[c] - e.black[c]) } else { v[3] }));
    assert!((before(shown[0])[1] - before(shown[1])[1]).abs() > 1e-4 && (before(shown[2])[1] - before(shown[3])[1]).abs() > 1e-4);
}

#[test]
fn a_black_and_white_photo_takes_no_colour_compression_and_keeps_its_value() {
    for paper in [None, Some(PaperStock::of("ilford-multigrade-fb-classic-3")), Some(PaperStock::ONI_DEFAULT)] {
        let mut s = PipelineSettings { print_paper: paper, ..unpapered(digital()) };
        s.print.colour_compression = Some(2.5);
        // Twin: a colour photo compresses its saturated colours.
        assert_eq!(conversion::stage47(&s).finish.compression, 2.5, "{paper:?}");
        s.mode = ConversionMode::Monochrome;
        assert_eq!((conversion::stage47(&s).finish.compression, s.print.colour_compression), (0.0, Some(2.5)), "{paper:?}");
    }
    // A colour photo turned black and white as a mode change turns it keeps its compression stored, and takes it again
    // turned back to colour.
    let mut colour = unpapered(digital());
    colour.print.colour_compression = Some(2.5);
    let turned = colour.carried(ConversionMode::Monochrome);
    assert_eq!((conversion::stage47(&turned).finish.compression, turned.print.colour_compression), (0.0, Some(2.5)));
    // Twin: back to colour, it compresses again.
    assert_eq!(conversion::stage47(&turned.carried(ConversionMode::Negative)).finish.compression, 2.5);
}
