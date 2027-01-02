//! Hyper-Tone, Shadows and Highlights: their kernels against their references, in the pass that holds them; the dark places lifted and the light ones
//! held by what surrounds them; one same light at every scale, crop and region; where it rests. Each verdict has a twin.

mod common;
#[path = "paper/frames.rs"]
mod frames;

use common::{V4, gap, graph, judge, mapped, noise, whole};
use frames::*;
use oni_graph::{Graph, Image, Rect, Source};
use oni_pipeline::{Inputs, Pipeline, Request, conversion, stages};
use oni_render::cpu::{self, Grid};
use oni_render::{Gaussian, HyperTone, Shoulder, Shown, Stage47, Surroundings};
use oni_settings::{ConversionMode, PipelineSettings, VirtualStock, cg};

/// `s` with Hyper-Tone at `amount`.
fn toned(s: PipelineSettings, amount: f32) -> PipelineSettings {
    let mut s = s;
    s.print.hyper_tone = amount;
    s
}

#[test]
fn every_mode_rests_on_none_and_a_measure_takes_none() {
    let laid = |s: &PipelineSettings| conversion::hyper_tone(s, &conversion::stage47(s)).map(|h| h.amount);
    for mode in ConversionMode::ALL {
        let s = PipelineSettings::rest(mode, true);
        assert_eq!(laid(&s), None, "{mode:?}");
        // Twin: a hand's amount is laid in every mode.
        assert_eq!(laid(&toned(s, 0.3)), Some(0.3), "{mode:?}");
    }
    let mut measured = toned(prepared_negative(), 1.0);
    measured.print.bypassed = true;
    assert_eq!(laid(&measured), None);
}

/// `image`'s moments, their blur, coefficients and second blur, on the references alone.
fn map_of(shares: &[V4], w: usize, h: usize, read: Rect) -> (Grid, V4) {
    let shares: Vec<V4> = (0..(read.w * read.h) as usize).map(|i| shares[(read.y as usize + i / read.w as usize) * w + read.x as usize + i % read.w as usize]).collect();
    assert!(read.bottom() as usize <= h);
    let (w, h) = (read.w as usize, read.h as usize);
    let blurred = |g: Grid, sigma: f64| {
        let k = |vertical| Gaussian { sigma: sigma as f32, vertical, transparent: false };
        cpu::gaussian(&cpu::gaussian(&g, &k(false)), &k(true))
    };
    let long = w.max(h) as f64;
    let moments = mapped(&shares, cpu::hyper_moments);
    let mean = [0, 1, 2, 3].map(|c| moments.iter().map(|m| f64::from(m[c])).sum::<f64>() as f32 / moments.len() as f32);
    let first = blurred(Grid::new(read.x, read.y, w, h, moments), HyperTone::REACH * long);
    let coefficients = Grid { pixels: mapped(&first.pixels, cpu::hyper_coefficients), ..first };
    (blurred(coefficients, HyperTone::REACH * long / 2.0), mean)
}

#[test]
fn the_gpu_draws_the_map_and_lays_it_as_their_references_do() {
    let Some(mut g) = graph("the_gpu_draws_the_map_and_lays_it_as_their_references_do") else { return };
    let (w, h) = (60, 40);
    // A dark half and a light one, noise on both: every branch of the law, an edge held between them.
    let shares: Vec<V4> = noise(w, h, 11, -0.1, 0.35).iter().enumerate().map(|(i, p)| if i as u32 % w < 25 { *p } else { [p[0] + 0.8, p[1] + 0.9, p[2] + 0.7, 1.0] }).collect();
    for s in [unpapered(prepared_negative()), endura(prepared_negative())] {
        let mut s = s;
        (s.print.exposure, s.print.shoulder, s.print.colour_sauce) = (0.4, 20.0, Some(0.6));
        let scans: Vec<V4> = shares.iter().map(|p| scan_at(&s, [0, 1, 2].map(|c| 0.5 + 1.2 * p[c]))).collect();
        let film = g.upload(w, h, &scans).unwrap();
        let k = conversion::stage47(&s);
        assert!(k.negative.is_some() && k.shoulder != Shoulder::NONE);
        // The windows' own shares, which a measure alone decompresses.
        let bare = Stage47 { shown: Shown::Shares, decompression: 1.0, film_share: 0.0, colour_sauce: oni_render::ColourSauce::NONE, shoulder: Shoulder::NONE, finish: oni_render::Finish::NONE, ..k };
        let read = mapped(&scans, |p| cpu::stage47(p, &bare));
        // A picture within the frame, so the map stops short of it and the tone fades past its edges.
        let frame = Rect::new(0, 0, w, h);
        let picture = stages::Picture { read: Rect::new(6, 4, 46, 30), edges: [3.5, 2.5, 54.5, 36.0] };
        let (drawn, mean) = map_of(&read, w as usize, h as usize, picture.read);
        let map = stages::hyper_map(stages::hyper_moments(Image::new(&film), &picture, &k), &picture);
        let other = map_of(&mapped(&read, |p| p.map(|v| 1.02 * v)), w as usize, h as usize, picture.read);
        judge("the map", &whole(&mut g, &map[0]), &drawn.pixels, &other.0.pixels);
        judge("its mean", &whole(&mut g, &map[1]), &[mean], &[other.1]);
        // Laid on the frame at the map's scale, its own colour laws and print past it.
        let on = |fade: f32| Surroundings { place: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], edges: picture.edges, fade };
        let shown = |t: V4| {
            let sauced = cpu::shoulder(cpu::colour_sauce(t, &k.colour_sauce), &k.shoulder);
            cpu::finish(match &k.shown { Shown::Paper(p) => cpu::paper(sauced, p), _ => cpu::inversion(sauced) }, &k.finish)
        };
        let faded = |h: HyperTone, fade: f32| -> Vec<V4> {
            let at = |i: usize| [(i as u32 % w) as f32 + 0.5, (i as u32 / w) as f32 + 0.5];
            read.iter().enumerate().map(|(i, p)| shown(cpu::hyper_tone(*p, at(i), &drawn, mean, &on(fade), &h))).collect()
        };
        let laid = |h: HyperTone| faded(h, (HyperTone::REACH * 46.0) as f32);
        for (amount, zones) in [(0.5, [0.0; 2]), (1.0, [0.0; 2]), (0.0, [-1.0, -0.8]), (0.0, [0.9, 1.0]), (0.5, [0.5, -0.4])] {
            let (h, less) = (HyperTone { amount, zones }, HyperTone { amount: 0.96 * amount, zones: zones.map(|z| 0.96 * z) });
            let out = whole(&mut g, &stages::hyper_toned(Image::new(&film), &k, &h, (&map, frame, &picture)));
            judge(&format!("{h:?} in the chain"), &out, &laid(h), &laid(less));
            judge(&format!("{h:?} past the picture"), &out, &laid(h), &faded(h, 1e6));
        }
    }
}

/// A photo of the prepared negative `long` wide: a dark left, a light right, both with a fine texture.
fn halves(g: &mut Graph, s: &PipelineSettings, long: u32) -> Source {
    let (w, h) = (long, long * 2 / 3);
    let pixels: Vec<V4> = (0..w * h)
        .map(|i| {
            let (x, y) = (((i % w) as f32 + 0.5) / w as f32, ((i / w) as f32 + 0.5) / h as f32);
            let fine = 0.08 * (x * 70.0).sin() * (y * 50.0).cos();
            let side = 1.0 / (1.0 + (-(x - 0.5) * 40.0).exp());
            scan_at(s, [0.75 + 0.6 * side + fine, 0.75 + 0.7 * side + fine, 0.75 + 0.75 * side + fine])
        })
        .collect();
    g.upload(w, h, &pixels).unwrap()
}

/// The mean light of `pixels`' columns from `a` to `b`, shares of their width `w`.
fn light(pixels: &[V4], w: usize, (a, b): (f32, f32)) -> f32 {
    let within: Vec<f32> = pixels.iter().enumerate().filter(|(i, _)| ((i % w) as f32 / w as f32) >= a && ((i % w) as f32 / w as f32) < b).map(|(_, p)| p[1]).collect();
    within.iter().sum::<f32>() / within.len() as f32
}

#[test]
fn the_dark_side_rises_the_light_one_falls_and_their_texture_keeps_its_contrast() {
    let Some(mut g) = graph("the_dark_side_rises_the_light_one_falls_and_their_texture_keeps_its_contrast") else { return };
    let mut p = Pipeline::new();
    let s = unpapered(prepared_negative()).per_pixel_only();
    let film = halves(&mut g, &s, 480);
    let mut shown = |s: &PipelineSettings| p.render(&mut g, &film, s, &Request::default(), &Inputs::default(), None).unwrap().1;
    let (off, on) = (shown(&toned(s.clone(), 0.0)), shown(&toned(s.clone(), 1.0)));
    let (dark, bright) = ((0.05, 0.3), (0.7, 0.95));
    let risen = light(&on, 480, dark) / light(&off, 480, dark);
    let held = light(&on, 480, bright) / light(&off, 480, bright);
    assert!(risen > 1.15 && held < 0.95, "{risen} {held}");
    // One pixel over its neighbour half a wave away, a texture finer than the surroundings.
    let row = 480 * 100;
    let spread = |v: &[V4], at: usize| (0..14).map(|d| v[row + at + d][1]).fold((f32::MAX, 0f32), |(a, b), x| (a.min(x), b.max(x)));
    let ratio = |v: &[V4], at: usize| { let (a, b) = spread(v, at); b / a };
    for at in [60, 400] {
        assert!(ratio(&on, at) > 0.95 * ratio(&off, at), "{at}: {} {}", ratio(&on, at), ratio(&off, at));
    }
    // Twin: at none no pass is laid, every bit as a photo that never held it.
    assert_eq!(shown(&s), off);
    assert_ne!(on, off);
}

/// Highlights lowers white itself and Shadows the darks, each its own side alone, every colour's hue and share kept.
#[test]
fn highlights_lowers_white_itself_shadows_the_darks_and_no_colour_turns() {
    let Some(mut g) = graph("highlights_lowers_white_itself_shadows_the_darks_and_no_colour_turns") else { return };
    let mut p = Pipeline::new();
    let s = unpapered(prepared_negative()).per_pixel_only();
    let film = halves(&mut g, &s, 480);
    let mut shown = |shadows: f32, highlights: f32| {
        let mut s = s.clone();
        (s.print.shadows, s.print.highlights) = (shadows, highlights);
        p.render(&mut g, &film, &s, &Request::default(), &Inputs::default(), None).unwrap().1
    };
    let off = shown(0.0, 0.0);
    let (dark, bright) = ((0.05, 0.3), (0.7, 0.95));
    let on = |v: &[V4], side: (f32, f32)| light(v, 480, side) / light(&off, 480, side);
    for (shadows, highlights, moved, kept) in [(0.0, -0.25, bright, dark), (0.0, 0.25, bright, dark), (0.25, 0.0, dark, bright), (-0.25, 0.0, dark, bright)] {
        let v = shown(shadows, highlights);
        let sense = (shadows + highlights).signum();
        assert!((on(&v, moved) - 1.0) * sense > 0.05 && (on(&v, kept) - 1.0).abs() < 0.03, "{shadows} {highlights}: {} {}", on(&v, moved), on(&v, kept));
    }
    // One gain on the three shares: their ratios stay, where the former law's one lift on them drew them together.
    let codes = |v: &[V4]| { let p = v[480 * 160 + 430]; [0, 1, 2].map(|c| cpu::screen_code(p[c])) };
    let (before, after) = (codes(&off), codes(&shown(0.0, -0.4)));
    assert!((after[0] / after[2] - before[0] / before[2]).abs() < 2e-3 && after[0] < 0.9 * before[0], "{before:?} {after:?}");
    let lifted = before.map(|v| v + after[0] - before[0]);
    assert!((lifted[0] / lifted[2] - before[0] / before[2]).abs() > 2e-3, "twin: {lifted:?}");
}

#[test]
fn a_photo_holds_the_same_light_at_every_scale_crop_and_region() {
    let Some(mut g) = graph("a_photo_holds_the_same_light_at_every_scale_crop_and_region") else { return };
    let mut p = Pipeline::new();
    let mut s = toned(unpapered(prepared_negative()).per_pixel_only(), 1.0);
    s.geometry.crop = cg::Rect::new(0.2, 0.1, 0.7, 0.8);
    s.geometry.measure_window = Some(cg::Rect::new(0.26, 0.17, 0.55, 0.6));
    let full = halves(&mut g, &s, 1500);
    let plate = g.materialise(&Image::new(&full).lanczos(0.4)).unwrap();
    let of = |scale: f64| Request { scale, ..Request::default() };
    let exported = p.image(&mut g, &full, &s, &of(1.0), &Inputs::default()).unwrap();
    let e = exported.extent();
    let whole_frame = g.render(&exported, e, None).unwrap();
    // The screen reads its surroundings off the preview, a zoom one region of the full scan.
    let on_plate = || Inputs { plate: Some(&plate), ..Inputs::default() };
    let zoomed = p.image(&mut g, &full, &s, &of(1.0), &on_plate()).unwrap();
    let region = Rect::new(e.x + 100, e.y + 90, 300, 200);
    let seen = g.render(&zoomed, region, None).unwrap();
    let same: Vec<V4> = (0..region.h * region.w).map(|i| whole_frame[((90 + i / region.w) * e.w + 100 + i % region.w) as usize]).collect();
    let (_, _, worst) = gap(&seen, &same);
    assert!(worst < 0.004, "a zoom departs from the export by {worst}");
    let request = Request { full_width: Some(1500.0), ..Request::default() };
    let screen = p.image(&mut g, &plate, &s, &request, &on_plate()).unwrap();
    let small = g.render(&screen, screen.extent(), None).unwrap();
    let reduced = whole(&mut g, &exported.lanczos(f64::from(screen.extent().w) / f64::from(e.w)));
    let mean = |v: &[V4]| v.iter().map(|p| p[1]).sum::<f32>() / v.len() as f32;
    assert!((mean(&small) - mean(&reduced)).abs() < 0.002, "{} {}", mean(&small), mean(&reduced));
    // Twin: a tenth less of it is another light.
    let less = p.image(&mut g, &full, &toned(s, 0.9), &of(1.0), &on_plate()).unwrap();
    assert!(gap(&g.render(&less, region, None).unwrap(), &same).2 > 0.004);
}

#[test]
fn the_film_and_the_holder_round_a_picture_lay_no_halo_on_it_and_keep_their_own_tones() {
    let Some(mut g) = graph("the_film_and_the_holder_round_a_picture_lay_no_halo_on_it_and_keep_their_own_tones") else { return };
    let mut p = Pipeline::new();
    let s = toned(unpapered(prepared_negative()).per_pixel_only(), 1.0);
    // The picture, one light all over, in 5 % of bare film then the holder.
    let (w, h) = (480u32, 320u32);
    let past = |i: u32| { let (x, y) = (i % w, i / w); x.min(w - 1 - x).min(y).min(h - 1 - y) };
    let pixels: Vec<V4> = (0..w * h).map(|i| scan_at(&s, [match past(i) { 0..24 => 1.9, 24..48 => 0.5, _ => 1.1 }; 3])).collect();
    let film = g.upload(w, h, &pixels).unwrap();
    let edge = (48.0 / f64::from(w), 48.0 / f64::from(h));
    let picture = cg::Rect::new(edge.0, edge.1, 1.0 - 2.0 * edge.0, 1.0 - 2.0 * edge.1);
    let on = |window: Option<cg::Rect>, amount: f32| { let mut s = toned(s.clone(), amount); s.geometry.measure_window = window; s };
    let mut shown = |s: &PipelineSettings| p.render(&mut g, &film, s, &Request::default(), &Inputs::default(), None).unwrap().1;
    // The picture's own row, from its edge to its middle.
    let spread = |v: &[V4]| (52..w / 2).map(|x| v[(h / 2 * w + x) as usize][1]).fold((f32::MAX, 0f32), |(a, b), x| (a.min(x), b.max(x)));
    let halo = |v: &[V4]| { let (a, b) = spread(v); b / a - 1.0 };
    let off = shown(&on(None, 0.0));
    let found = shown(&on(Some(picture), 1.0));
    // A window laid over all of the bare film still reads the picture alone.
    let wide = shown(&on(Some(cg::Rect::new(edge.0 - 0.05, edge.1 - 0.05, picture.width + 0.1, picture.height + 0.1)), 1.0));
    assert!(halo(&found) < 0.002 && halo(&wide) < 0.01, "{} {}", halo(&found), halo(&wide));
    let holder = |v: &[V4]| v[(h / 2 * w + 2) as usize][1];
    assert!((holder(&found) - holder(&off)).abs() < 1e-4, "{} {}", holder(&found), holder(&off));
    // Twin: read over the whole frame, the film lifts the picture beside it and the holder moves.
    let whole = shown(&on(None, 1.0));
    assert!(halo(&whole) > 0.1 && (holder(&whole) - holder(&off)).abs() > 0.01, "{} {}", halo(&whole), holder(&whole));
}

#[test]
fn the_edge_laid_round_a_digital_photo_moves_none_of_its_light() {
    let Some(mut g) = graph("the_edge_laid_round_a_digital_photo_moves_none_of_its_light") else { return };
    let mut p = Pipeline::new();
    let mut s = toned(PipelineSettings::rest(ConversionMode::Digital, false).on_stock(VirtualStock::NEUTRAL).per_pixel_only(), 1.0);
    s.grain.amount = 0.0;
    let (w, h) = (360, 240);
    let pixels: Vec<V4> = (0..w * h).map(|i| { let v = 0.03 + 0.5 * (i % w) as f32 / w as f32; [v, v, v, 1.0] }).collect();
    let scene = g.upload(w, h, &pixels).unwrap();
    let bare = whole_of(&mut p, &mut g, &scene, &s, &Request::default());
    s.film_edge = oni_settings::blocks::FilmEdge { film: true, white: true };
    let edged = p.image(&mut g, &scene, &s, &Request::default(), &Inputs::default()).unwrap();
    assert!(edged.extent().w > w, "an edge is laid");
    // Clear of the line the film is joined along.
    let inner = Rect::new(4, 4, w - 8, h - 8);
    let within = g.render(&edged, inner, None).unwrap();
    let own = |v: &[V4]| -> Vec<V4> { (0..inner.w * inner.h).map(|i| v[((4 + i / inner.w) * w + 4 + i % inner.w) as usize]).collect() };
    let worst = gap(&within, &own(&bare)).2;
    assert!(worst < 1e-4, "{worst}");
    // Twin: another amount is another light.
    s.film_edge = oni_settings::blocks::FilmEdge::NONE;
    assert!(gap(&own(&whole_of(&mut p, &mut g, &scene, &toned(s, 0.9), &Request::default())), &own(&bare)).2 > 1e-4);
}

#[test]
fn a_digital_photo_takes_it_off_its_scan_as_off_its_scene() {
    let Some(mut g) = graph("a_digital_photo_takes_it_off_its_scan_as_off_its_scene") else { return };
    let mut p = Pipeline::new();
    let mut s = toned(PipelineSettings::rest(ConversionMode::Digital, false).on_stock(VirtualStock::NEUTRAL).per_pixel_only(), 1.0);
    s.grain.amount = 0.0;
    let (w, h) = (480, 320);
    let pixels: Vec<V4> = (0..w * h).map(|i| { let v = if i % w < 200 { 0.03 } else { 0.5 }; [v, v, v, 1.0] }).collect();
    let scene = g.upload(w, h, &pixels).unwrap();
    let request = Request::default();
    let direct = whole_of(&mut p, &mut g, &scene, &s, &request);
    let scan = p.scan(&mut g, &scene, &s, &request, &Inputs::default()).unwrap();
    let scan = g.materialise(&scan).unwrap();
    let read = p.on_scan(&mut g, &scan, &s, &request, &Inputs::default()).unwrap();
    let read = whole(&mut g, &read);
    let (_, _, worst) = gap(&read, &direct);
    assert!(worst < 0.004, "{worst}");
    // Twin: without it the dark side stands lower.
    let off = whole_of(&mut p, &mut g, &scene, &toned(s.clone(), 0.0), &request);
    assert!(direct[(160 * w + 60) as usize][1] > 1.1 * off[(160 * w + 60) as usize][1]);
}

fn whole_of(p: &mut Pipeline, g: &mut Graph, source: &Source, s: &PipelineSettings, request: &Request) -> Vec<V4> {
    let image = p.image(g, source, s, request, &Inputs::default()).unwrap();
    whole(g, &image)
}
