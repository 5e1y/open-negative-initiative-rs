//! The film and the white laid round a digital photo: on the GPU against their scalar reference, past the photo alone, and
//! the same at every scale.

mod common;

use common::{graph, judge, noise, whole};
use oni_graph::{Image, Rect};
use oni_pipeline::{Inputs, Pipeline, Request, film_edge};
use oni_render::cpu::{self, Grid};
use oni_settings::blocks::FilmEdge;
use oni_settings::frame::Geometry;
use oni_settings::{ConversionMode, PipelineSettings};

const FILM: FilmEdge = FilmEdge { film: true, white: false };
const WHITE: FilmEdge = FilmEdge { film: false, white: true };
const BOTH: FilmEdge = FilmEdge { film: true, white: true };
const SEED: [u32; 2] = [0x5eed_1234, 0xfeed_0042];

fn digital(edge: FilmEdge) -> PipelineSettings {
    PipelineSettings { film_edge: edge, ..PipelineSettings::rest(ConversionMode::Digital, true) }
}

#[test]
fn the_edge_drawn_matches_its_reference_each_way_it_lies() {
    let Some(mut g) = graph("the_edge_drawn_matches_its_reference_each_way_it_lies") else { return };
    // Coarse as a tile and fine as a full decode's corner, upright and along.
    for (w, h) in [(96, 64), (64, 96), (300, 200)] {
        let pixels = noise(w, h, 3, 0.0, 1.0);
        let input = g.upload(w, h, &pixels).unwrap();
        for (edge, silver) in [(FILM, false), (WHITE, false), (BOTH, false), (BOTH, true)] {
            let photo = Rect::new(0, 0, w, h);
            let out = film_edge::around(&digital(edge), photo);
            let k = oni_render::FilmEdge { photo: [0, 0, w as i32, h as i32], film: edge.film, white: edge.white, silver, black: [0.002, 0.003, 0.004], seed: SEED };
            let drawn = whole(&mut g, &Image::new(&input).then(oni_pipeline::stages::Edged { k, extent: out }));
            let grid = Grid::new(0, 0, w as usize, h as usize, pixels.clone());
            let on = |k: &oni_render::FilmEdge| cpu::film_edge(&grid, [out.x, out.y, out.w as i32, out.h as i32], k).pixels;
            // Twin: another photo's arrangement.
            let twin = oni_render::FilmEdge { seed: [SEED[0] + 1, SEED[1]], ..k };
            judge(&format!("{w} by {h}, {edge:?}, silver {silver}"), &drawn, &on(&k), &on(&twin));
        }
    }
}

/// `edge`'s render of a flat grey scene of `w` by `h`, with its extent.
fn rendered(g: &mut oni_graph::Graph, s: &PipelineSettings, (w, h): (u32, u32)) -> (Rect, Vec<[f32; 4]>) {
    let source = g.upload(w, h, &vec![[0.18, 0.18, 0.18, 1.0]; (w * h) as usize]).unwrap();
    let inputs = Inputs { seed: SEED, ..Inputs::default() };
    Pipeline::new().render(g, &source, s, &Request::default(), &inputs, None).unwrap()
}

#[test]
fn an_edge_grows_the_frame_and_keeps_every_pixel_well_inside_the_photo() {
    let Some(mut g) = graph("an_edge_grows_the_frame_and_keeps_every_pixel_well_inside_the_photo") else { return };
    let (plain_at, plain) = rendered(&mut g, &digital(FilmEdge::NONE), (180, 120));
    assert_eq!(plain_at, Rect::new(0, 0, 180, 120));
    for edge in [FILM, WHITE, BOTH] {
        let s = digital(edge);
        let (at, laid) = rendered(&mut g, &s, (180, 120));
        assert_eq!(at, film_edge::shown(&s, Rect::new(0, 0, 180, 120), 1.0), "{edge:?}: the size said is the one rendered");
        assert!(at.x < 0 && at.y < 0 && at.right() > 180 && at.bottom() > 120, "{edge:?} grows every side: {at:?}");
        let read = |x: i32, y: i32| laid[((y - at.y) as usize) * at.w as usize + (x - at.x) as usize];
        assert!((4..116).all(|y| (4..176).all(|x| read(x, y) == plain[(y * 180 + x) as usize])), "{edge:?}: the photo's pixels are its own");
        // The rim is white where the holder shows, dark film where it does not.
        let corner = read(at.x, at.y);
        assert!(if edge.white { corner[..3].iter().all(|v| *v > 0.99) } else { corner[..3].iter().all(|v| *v < 0.2) }, "{edge:?}: {corner:?}");
    }
    // Both sides across the film hold holes: a bright rim on dark film.
    let (at, laid) = rendered(&mut g, &digital(FILM), (900, 600));
    let bright = |row: i32| (0..at.w as usize).filter(|x| laid[((row - at.y) as usize) * at.w as usize + x][1] > 0.15).count();
    assert!((-18..-12).any(|y| bright(y) > 60) && (612..618).any(|y| bright(y) > 60), "perforations above and below");
    assert!((-6..-3).all(|y| bright(y) == 0), "twin: none on the film between them and the photo");
}

#[test]
fn a_scan_and_a_measure_take_no_edge_and_a_turned_photo_turns_its_film() {
    let input = Rect::new(0, 0, 600, 400);
    let scan = PipelineSettings { film_edge: BOTH, ..PipelineSettings::rest(ConversionMode::Negative, true) };
    assert_eq!(film_edge::shown(&scan, input, 1.0), input, "a scan has its own edge");
    let along = film_edge::shown(&digital(BOTH), input, 1.0);
    let turned = PipelineSettings { geometry: Geometry { quarter_turns: 1, ..Geometry::default() }, ..digital(BOTH) };
    let up = film_edge::shown(&turned, input, 1.0);
    assert_eq!((up.w, up.h), (along.h, along.w), "the perforations follow the photo's long sides");
    // Twin: the margins are not alike, so an unturned film would say another size.
    assert_ne!(along.w - 600, along.h - 400);
    let Some(mut g) = graph("a_scan_and_a_measure_take_no_edge_and_a_turned_photo_turns_its_film") else { return };
    let source = g.upload(60, 40, &vec![[0.18, 0.18, 0.18, 1.0]; 2400]).unwrap();
    let measure = Request { measuring: true, ..Request::default() };
    let read = Pipeline::new().image(&mut g, &source, &digital(BOTH), &measure, &Inputs::default()).unwrap();
    assert_eq!(read.extent(), Rect::new(0, 0, 60, 40), "a measure reads the photo alone");
}
