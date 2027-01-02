//! The lamps of a digital photo's scene given back the light their sensor cut, for the halation alone: the kernel against its
//! reference, then the halo a night's lamp has and the veil a bright scene has not; each verdict with a twin.

mod common;

use common::{V4, graph, judge, mapped, whole};
use oni_graph::{Graph, Image, Rect};
use oni_pipeline::{Pipeline, Request, film, halation, stages};
use oni_render::{Lamp, cpu};
use oni_settings::{ConversionMode, PipelineSettings, VirtualStock};

/// A digital photo on `stock` with its halation of `amount` alone, neither colour law nor lifted black past it.
fn haloed(stock: VirtualStock, amount: f32) -> PipelineSettings {
    let mut s = PipelineSettings::rest(ConversionMode::Digital, true).on_stock(stock).per_pixel_only();
    (s.grain.amount, s.bloom.size, s.halation.amount, s.halation.size) = (0.0, 0.0, amount, 200.0);
    (s.print.colour_sauce, s.print.hue_bands, s.print.black_lift) = (Some(0.0), Some(0.0), 0.0);
    s
}

/// The pixels of a `side`-square render between `inner` and `outer` from its centre, by index.
fn ring(side: u32, inner: f32, outer: f32) -> Vec<usize> {
    let c = side as f32 / 2.0;
    (0..(side * side) as usize)
        .filter(|i| {
            let (x, y) = ((*i as u32 % side) as f32 + 0.5 - c, (*i as u32 / side) as f32 + 0.5 - c);
            let r = (x * x + y * y).sqrt();
            r >= inner && r < outer
        })
        .collect()
}

#[test]
fn a_lamp_takes_back_its_light_and_the_scene_under_the_cut_none() {
    let Some(mut g) = graph("a_lamp_takes_back_its_light_and_the_scene_under_the_cut_none") else { return };
    let extent = Rect::new(5, 3, 61, 43);
    let white = film::saturation();
    let k = Lamp { white, gain: halation::LAMP_GAIN };
    let pixels = common::noise(extent.w, extent.h, 17, 0.0, 1.2 * white);
    let input = g.upload_at(extent, &pixels).unwrap();
    let out = whole(&mut g, &Image::new(&input).then(stages::lamp(&k)));
    // Twin: the saturation read a tenth too high.
    let reference = mapped(&pixels, |p| cpu::lamp(p, &k));
    judge("lamp", &out, &reference, &mapped(&pixels, |p| cpu::lamp(p, &Lamp { white: 1.1 * white, ..k })));
    let given = |light: f32| cpu::lamp([light, 0.5 * light, 0.1 * light, 1.0], &k);
    let (grey, cut) = (given(0.6 * white), given(white));
    assert_eq!((grey[0], grey[3]), (0.6 * white, 1.0), "a light under the cut is what the sensor read");
    assert!((cut[0] / white - k.gain).abs() < 1e-3 && (cut[1] / cut[0] - 0.5).abs() < 1e-4, "a cut one its whole gain, its colour kept: {cut:?}");
}

/// The halo a photo's lamp has over its night, and the veil the same amount lays on a bright scene with none.
#[test]
fn a_night_lamp_has_a_red_halo_and_a_bright_scene_no_veil() {
    let Some(mut g) = graph("a_night_lamp_has_a_red_halo_and_a_bright_scene_no_veil") else { return };
    let side = 800u32;
    let white = film::saturation();
    let mut pipeline = Pipeline::new();
    let mut rises = |g: &mut Graph, stock: VirtualStock, light: f32, ground: f32, amount: f32| -> [f32; 3] {
        let c = side as f32 / 2.0;
        let pixels: Vec<V4> = (0..side * side)
            .map(|i| {
                let (x, y) = ((i % side) as f32 + 0.5 - c, (i / side) as f32 + 0.5 - c);
                let v = if x * x + y * y < 64.0 { light } else { ground };
                [v, v, v, 1.0]
            })
            .collect();
        let source = g.upload(side, side, &pixels).unwrap();
        let mut render = |amount: f32| {
            let s = haloed(stock, amount);
            let image = pipeline.image(g, &source, &s, &Request { full_width: Some(f64::from(side)), ..Request::default() }, &Default::default()).unwrap();
            whole(g, &image)
        };
        let (lit, plain) = (render(amount), render(0.0));
        let halo = ring(side, 12.0, 16.0);
        std::array::from_fn(|c| halo.iter().map(|i| cpu::screen_code(lit[*i][c]) - cpu::screen_code(plain[*i][c])).sum::<f32>() / halo.len() as f32)
    };
    let neutral = VirtualStock::NEUTRAL;
    let [halo, green, blue] = rises(&mut g, neutral, white, 0.01, 0.92);
    let [faint, ..] = rises(&mut g, neutral, white, 0.01, 0.10);
    let [veil, ..] = rises(&mut g, neutral, 0.6 * white, 0.6 * white, 0.92);
    println!("the red's code rises by {halo:.3} beside a night's lamp under a high amount, {faint:.3} under a low one; {veil:.4} over a bright scene");
    assert!(halo > 0.1 && faint > 0.004 && faint < 0.25 * halo, "{halo} {faint}");
    assert!(veil < 0.03, "a bright scene's veil: {veil}");
    // Twin: the same source just under the cut, a light no lamp gives back, has almost no halo.
    let [dull, ..] = rises(&mut g, neutral, 0.69 * white, 0.01, 0.92);
    assert!(dull < 0.2 * halo, "twin: {dull}");
    println!("the halo's green rises by {green:.4}, its blue by {blue:.4}");
    assert!(green < 0.1 * halo && blue < 0.02, "a halo is red at its lamp too, never orange: {green} {blue}");
    // Twin: a silver film's halo rises on every channel.
    let [_, silver, _] = rises(&mut g, VirtualStock::of("kodak-tri-x-400"), white, 0.01, 0.92);
    assert!(silver > 0.1, "twin: {silver}");
}
