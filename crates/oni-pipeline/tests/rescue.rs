//! The laboratory's recipe laid on a scan: its kernel against its reference, one same picture at every scale, turn and crop,
//! its amount, its maps drawn once, and the photos it leaves alone; each verdict with a twin.

mod common;

use common::{V4, gap, graph, judge, whole};
use oni_graph::{Graph, Image, Rect, Source};
use oni_pipeline::stages::Rescued;
use oni_pipeline::{Inputs, Pipeline, Request};
use oni_render::Rescue as Kernel;
use oni_render::cpu::{self, Grid};
use oni_settings::axis::graduation;
use oni_settings::frame::RollReference;
use oni_settings::rescue::{Recipe, Rescue};
use oni_settings::{ConversionMode, PipelineSettings};

#[test]
fn a_recipe_s_map_laid_on_a_scan_matches_its_reference() {
    let Some(mut g) = graph("a_recipe_s_map_laid_on_a_scan_matches_its_reference") else { return };
    let extent = Rect::new(0, 0, 61, 43);
    let pixels = common::noise(extent.w, extent.h, 41, 0.0, 1.0);
    let input = g.upload_at(extent, &pixels).unwrap();
    let drawn = Rect::new(0, 0, 29, 23);
    let mut map = common::noise(drawn.w, drawn.h, 43, 0.0, 0.8);
    map.iter_mut().for_each(|m| m[3] = 0.7 * m[1]);
    let plate = g.upload_at(drawn, &map).unwrap();
    let (grid, map_grid) = (Grid::new(0, 0, 61, 43, pixels.clone()), Grid::new(0, 0, 29, 23, map));
    let k = Kernel { gain: [1.4, 1.0, 0.8], pedestal: 3e-4, log_guard: 4e-5, black: [0.2, 0.5, 0.7], span: [0.9, 1.1, 1.3], light: [0.3, 0.5, 0.2], amount: 0.8 };
    // A render at 0.42 of the map's scale, its edges reading the map's.
    let place = [[0.42, 0.0, 1.7], [0.0, 0.41, 2.3]];
    let out = whole(&mut g, &Image::new(&input).then_reading(Rescued { k, place, drawn }, &[Image::new(&plate)]));
    let read = |k: &Kernel| -> Vec<V4> { (0..pixels.len()).map(|i| cpu::rescue(&grid, [(i % 61) as f32 + 0.5, (i / 61) as f32 + 0.5], &map_grid, place, k)).collect() };
    // Twin: the pixel's own detail left out.
    judge("rescue", &out, &read(&k), &read(&Kernel { light: [0.0; 3], ..k }));
}

/// A thin colour negative `long` pixels wide: a picture of a few places, each layer within a third of its window.
fn thin(g: &mut Graph, long: u32) -> Source {
    let (w, h) = (long, long * 2 / 3);
    let pixels: Vec<V4> = (0..w * h)
        .map(|i| {
            let (x, y) = (((i % w) as f32 + 0.5) / w as f32, ((i / w) as f32 + 0.5) / h as f32);
            let tone = 0.5 + 0.3 * (x * 9.0).sin() * (y * 7.0).cos() + 0.2 * x;
            let d = [0.25 + 0.20 * tone, 0.55 + 0.25 * tone * (0.9 + 0.1 * y), 0.80 + 0.22 * tone];
            let [r, g, b] = d.map(|d: f32| 10f32.powf(-d));
            [r, g, b, 1.0]
        })
        .collect();
    g.upload(w, h, &pixels).unwrap()
}

/// That negative on a roll's window, drawn by `recipe`.
fn ruined(recipe: Option<Recipe>) -> PipelineSettings {
    let mode = ConversionMode::Negative;
    let share = |d: [f32; 3]| d.map(|d| graduation::fraction(d, mode));
    let (black, white) = ([0.25, 0.55, 0.80], [1.05, 1.55, 1.90]);
    let mut s = PipelineSettings::rest(mode, true).per_pixel_only();
    s.roll_reference = Some(RollReference { black: share(black), white: share(white), ..Default::default() });
    for (c, levels) in [&mut s.levels.red, &mut s.levels.green, &mut s.levels.blue].into_iter().enumerate() {
        (levels.black, levels.white) = (black[c], white[c]);
    }
    // Its surroundings would move with a turn or a crop, the recipe alone being read here.
    s.print.hyper_tone = Some(0.0);
    s.rescue = recipe.map(Rescue::whole);
    s
}

fn shown(g: &mut Graph, p: &mut Pipeline, source: &Source, s: &PipelineSettings, request: &Request) -> (Rect, Vec<V4>) {
    p.render(g, source, s, request, &Inputs::default(), None).unwrap()
}

/// The range of the picture's lightness between its hundredths.
fn reach(pixels: &[V4]) -> f32 {
    let mut y: Vec<f32> = pixels.iter().map(|p| p[1]).collect();
    y.sort_by(f32::total_cmp);
    y[y.len() * 99 / 100] - y[y.len() / 100]
}

#[test]
fn a_thin_negative_is_drawn_and_its_amount_doses_it() {
    let Some(mut g) = graph("a_thin_negative_is_drawn_and_its_amount_doses_it") else { return };
    let (mut p, source) = (Pipeline::new(), thin(&mut g, 600));
    let mut at = |s: &PipelineSettings| shown(&mut g, &mut p, &source, s, &Request::default()).1;
    let (plain, drawn) = (at(&ruined(None)), at(&ruined(Some(Recipe::Ends))));
    assert!(reach(&drawn) > 2.0 * reach(&plain), "{} from {}", reach(&drawn), reach(&plain));
    let dosed = |amount| PipelineSettings { rescue: Some(Rescue { recipe: Recipe::Ends, amount }), ..ruined(None) };
    let half = at(&dosed(0.5));
    assert!(reach(&plain) < reach(&half) && reach(&half) < reach(&drawn));
    // None of it is the photo's own conversion, bit for bit.
    assert_eq!(at(&dosed(0.0)), plain);
}

#[test]
fn each_recipe_shows_one_picture_at_every_scale() {
    let Some(mut g) = graph("each_recipe_shows_one_picture_at_every_scale") else { return };
    let mut p = Pipeline::new();
    let (large, small) = (thin(&mut g, 1800), thin(&mut g, 600));
    let reduced = Request { full_width: Some(1800.0), ..Request::default() };
    for recipe in Recipe::ALL {
        let s = ruined(Some(recipe));
        let (e, whole) = shown(&mut g, &mut p, &large, &s, &Request::default());
        let (f, little) = shown(&mut g, &mut p, &small, &s, &reduced);
        // Pixel (x, y) of the small one is centred on (3x + 1, 3y + 1) of the large, its border left to the reduction.
        let pairs = (4..f.h - 4).flat_map(|y| (4..f.w - 4).map(move |x| ((y * f.w + x) as usize, ((3 * y + 1) * e.w + 3 * x + 1) as usize)));
        let (a, b): (Vec<V4>, Vec<V4>) = pairs.map(|(i, j)| (little[i], whole[j])).unzip();
        let (_, _, most) = gap(&a, &b);
        println!("{recipe:?}: {:?}", gap(&a, &b));
        assert!(most < 0.03, "{recipe:?} moves by {most} between scales");
    }
    // Twin: another recipe's picture is another.
    let [a, b] = [Recipe::Ends, Recipe::Silver].map(|r| shown(&mut g, &mut p, &small, &ruined(Some(r)), &reduced).1);
    assert!(gap(&a, &b).2 > 0.03);
}

#[test]
fn a_turn_or_a_crop_leaves_the_recipe_where_it_was() {
    let Some(mut g) = graph("a_turn_or_a_crop_leaves_the_recipe_where_it_was") else { return };
    let (mut p, source) = (Pipeline::new(), thin(&mut g, 600));
    let window = oni_settings::cg::Rect { x: 0.1, y: 0.1, width: 0.5, height: 0.7 };
    let mut s = ruined(Some(Recipe::Places));
    s.geometry.measure_window = Some(window);
    let mut at = |s: &PipelineSettings| shown(&mut g, &mut p, &source, s, &Request::default());
    let (e, upright) = at(&s);
    let mut turned = s.clone();
    turned.geometry.rotate(1, (600.0, 400.0));
    let (f, quarter) = at(&turned);
    assert_eq!((e.w, e.h), (f.h, f.w), "a quarter turn");
    let back: Vec<V4> = (0..e.area() as u32).map(|i| quarter[((e.w - 1 - i % e.w) * f.w + i / e.w) as usize]).collect();
    assert!(gap(&back, &upright).2 < 1e-3, "the turn moved the picture by {}", gap(&back, &upright).2);
    let mut cropped = s.clone();
    cropped.geometry.crop = oni_settings::cg::Rect { x: 0.25, y: 0.25, width: 0.5, height: 0.5 };
    let (c, inside) = at(&cropped);
    let same: Vec<V4> = (0..c.h).flat_map(|y| (0..c.w).map(move |x| ((y + e.h / 4) * e.w + x + e.w / 4) as usize)).map(|i| upright[i]).collect();
    assert!(gap(&inside, &same).2 < 1e-3, "the crop moved the picture by {}", gap(&inside, &same).2);
    // Twin: another window reads other tones.
    s.geometry.measure_window = Some(oni_settings::cg::Rect { x: 0.6, ..window });
    assert!(gap(&at(&s).1, &upright).2 > 1e-3);
}

#[test]
fn only_a_negative_on_its_bare_film_takes_a_recipe() {
    let on = ruined(Some(Recipe::Ends));
    assert!(on.rescued().is_some());
    let awaiting = RollReference { awaiting_base: true, ..on.roll_reference.clone().unwrap() };
    let kept = [
        PipelineSettings { mode: ConversionMode::Digital, ..on.clone() },
        PipelineSettings { mode: ConversionMode::Positive, ..on.clone() },
        PipelineSettings { inverted_source: true, ..on.clone() },
        PipelineSettings { roll_reference: None, ..on.clone() },
        PipelineSettings { roll_reference: Some(awaiting), ..on.clone() },
    ];
    assert!(kept.iter().all(|s| s.rescued().is_none()));
}
