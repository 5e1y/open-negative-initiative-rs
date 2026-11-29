//! The print's finish past the paper or the pure inversion: with no paper at rest it lays nothing, to the bit; each
//! paper rests on the compression its file bakes and on pure ends, its marks the black and the white its own print lays;
//! the sliders act with or without a paper; the GPU its reference. Each verdict has a twin.

mod common;
#[path = "paper/frames.rs"]
mod frames;

use common::{V4, graph, judge, mapped, noise, whole};
use frames::*;
use oni_graph::Image;
use oni_pipeline::{conversion, stages};
use oni_render::{Finish, cpu};
use oni_settings::{PaperStock, PipelineSettings};

#[test]
fn with_no_paper_at_rest_the_finish_lays_nothing_and_its_sliders_still_act() {
    let s = unpapered(digital());
    let k = conversion::stage47(&s);
    assert_eq!(k.finish, Finish::NONE);
    let mut lifted = s.clone();
    (lifted.print.colour_compression, lifted.print.black_lift, lifted.print.white_lift) = (Some(1.0), 0.02, 0.1);
    let f = conversion::stage47(&lifted).finish;
    assert_eq!((f.compression, f.black, f.white), (1.0, [0.02; 3], [0.9; 3]), "neutral, on the rails' own units");
    // Twin: the inversion's pixels move under them.
    let pixel = [0.2, 0.5, 0.8, 1.0];
    assert!(cpu::stage47(pixel, &conversion::stage47(&lifted)) != cpu::stage47(pixel, &k));
}

#[test]
fn every_paper_rests_on_its_files_finish_its_ends_the_light_its_print_lays() {
    for p in PaperStock::all() {
        let s = PipelineSettings { print_paper: Some(p), ..digital() };
        let (k, rests) = (conversion::stage47(&s), p.rests().expect("every shipped paper bakes its rests"));
        // At rest, its compression and pure ends; on its marks, its own black and white.
        assert_eq!((k.finish.compression, k.finish.black, k.finish.white), (rests.compression, [0.0; 3], [1.0; 3]), "{p:?}");
        let own = conversion::stage47(&own_ends(s.clone())).finish;
        let off = (0..3).map(|c| (own.black[c] - rests.black[c]).abs().max((own.white[c] - rests.white[c]).abs())).fold(0.0f32, f32::max);
        // The baked white is the light the paper lays on the window's white, as the pipeline prints it.
        let white = k.paper().unwrap().white;
        let printed = (0..3).map(|c| (white[c] - rests.white[c]).abs()).fold(0.0f32, f32::max);
        println!("{}: compression {:.3}, black {:?}, white {:?}; its print's white within {printed:.1e}", p.name(), rests.compression, rests.black, rests.white);
        assert!(off < 1e-6 && printed < 1e-4, "{p:?}: {off} {printed}");
        // Twin: the lifts moved write their finish, and another paper picked keeps them, its compression its own.
        let mut moved = s.clone();
        moved.print.black_lift = 0.04;
        assert!(conversion::stage47(&moved).finish.black != k.finish.black);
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
    for f in [Finish { compression: 0.27, black: [0.004, 0.005, 0.005], white: [0.71, 0.72, 0.76] }, Finish { compression: 2.5, ..Finish::NONE }] {
        let out = whole(&mut g, &Image::new(&source).then(stages::finish(&f)));
        let twin = Finish { compression: f.compression + 0.2, ..f };
        judge(&format!("finish {f:?}"), &out, &mapped(&pixels, |p| cpu::finish(p, &f)), &mapped(&pixels, |p| cpu::finish(p, &twin)));
    }
}
