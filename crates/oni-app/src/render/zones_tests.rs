//! The zones a render carries: measured on its own recipe and proof, kept through a pan, given back by an Undo, and
//! the print's ends hatching the zones past them.

use super::*;
use crate::display::Screen;
use crate::zones::{ZONES, ZoneMap, lightness};
use oni_colour::{OutputProfile, Space};
use oni_settings::cg::Rect as Fraction;
use std::sync::mpsc;
use std::time::Duration;

#[path = "../../../oni-colour/tests/common/mod.rs"]
mod stand_in;

/// A frame whose light climbs across it and down over three decades, laid on the GPU; none where no adapter is.
fn ramp() -> Option<(Shared, Arc<Negative>)> {
    let engine = Engine::shared(&Device::open().ok()?);
    let (w, h) = (1500usize, 1000usize);
    let light = |i: usize| 0.002 * 500f32.powf(0.7 * (i % w) as f32 / w as f32 + 0.3 * (i / w) as f32 / h as f32);
    let pixels = (0..w * h).map(|i| [light(i), light(i) * 0.9, light(i) * 1.1, 1.0]).collect();
    let decoded = Decoded { linear: Linear { width: w, height: h, pixels }, full_width: w as f64, undeclared: None, seed: [0, 0] };
    let negative = engine.prepare(decoded).ok()?;
    Some((engine, Arc::new(negative)))
}

/// The frame cropped and turned a little.
fn framed() -> PipelineSettings {
    let mut s = PipelineSettings::default();
    s.geometry.crop = Fraction { x: 0.1, y: 0.05, width: 0.8, height: 0.85 };
    s.geometry.angle = 3.0;
    s
}

/// One render of `settings` through the render thread, zones asked on `screen`.
fn rendered(engine: &Shared, negative: &Arc<Negative>, settings: PipelineSettings, view: Option<View>) -> Done {
    let (tx, rx) = mpsc::channel();
    let worker = Worker::new(Box::new(engine.clone()), move |d| {
        if let Delivery::Render(d) = d {
            let _ = tx.send(d);
        }
    });
    let (kind, asked) = (crate::timing::Kind::Notch, Instant::now());
    let (negative, zones) = (negative.clone(), Some(Screen::DisplayP3));
    worker.submit(Job { revision: 1, path: PathBuf::new(), negative, settings, kind, asked, view, reference: None, held: false, counted: true, inputs: [false; 2], zones });
    rx.recv_timeout(Duration::from_secs(60) * super::tests::stretch()).expect("a render").expect("a picture")
}

/// The zone map of a picture read back, measured on the CPU as the kernel's reference measures it.
fn measured(engine: &Shared, picture: &Source) -> (ZoneMap, Vec<f32>) {
    let e = picture.extent();
    let pixels = engine.lock().unwrap().graph.render(&Image::new(picture), e, None).unwrap();
    let screen = Screen::DisplayP3;
    let k = oni_render::ZoneCells::new([0, 0], [e.w, e.h], screen.matrix(), screen.back());
    let sums = oni_render::cpu::zone_cells(&oni_render::Image::new(e.w as usize, e.h as usize, pixels), &k);
    let means = sums.iter().map(|s| if s[1] > 0.0 { s[0] / s[1] } else { 0.0 }).collect();
    (ZoneMap::of(k.grid, &sums), means)
}

/// The cells where two maps part, and how far each such cell's own light lies from the limit between its zones, in L*.
fn parted(zones: &ZoneMap, map: &ZoneMap, means: &[f32]) -> Vec<f32> {
    (0..map.cells.len())
        .filter(|&i| zones.cells[i] != map.cells[i])
        .map(|i| {
            let l = lightness(means[i]);
            (l - 10.0 * (l / 10.0).floor() - 5.0).abs()
        })
        .collect()
}

#[test]
fn the_zones_are_those_of_the_render_they_ride_with_proofed_cropped_and_turned() {
    let Some((engine, negative)) = ramp() else { return eprintln!("no adapter: the zones are not exercised") };
    engine.lock().unwrap().proof.wanted = Some(crate::proof::wanted(Space::Srgb, false));
    let done = rendered(&engine, &negative, framed(), None);
    let zoned = done.zones.clone().expect("the zones asked ride with the render");
    let (map, means) = measured(&engine, &done.picture);
    assert_eq!(zoned.map.grid, map.grid, "one grid on the render and on the histogram's smaller picture");
    let held: std::collections::BTreeSet<_> = map.cells.iter().flatten().collect();
    assert!(held.len() >= 5, "the ramp spans {held:?}");
    // The histogram's picture is smaller than the render: a cell parts only where its light lies on a zone's limit.
    let apart = parted(&zoned.map, &map, &means);
    let worst = apart.iter().copied().fold(0.0, f32::max);
    println!("{} of {} cells part, the worst {worst:.2} L* from a limit", apart.len(), map.cells.len());
    assert!(apart.len() * 20 <= map.cells.len() && worst < 0.5, "{apart:?}");
    // Twin: the render a third of a stop brighter parts on cells far from any limit.
    let mut brighter = framed();
    brighter.print.exposure += 0.33;
    let other = rendered(&engine, &negative, brighter, None);
    let (bright, bright_means) = measured(&engine, &other.picture);
    let apart = parted(&zoned.map, &bright, &bright_means);
    assert!(apart.iter().any(|d| *d > 1.0), "the brighter render's zones read as the first's");
}

#[test]
fn a_pan_measures_nothing_and_an_undone_slider_gives_the_earlier_zones_back() {
    let Some((engine, negative)) = ramp() else { return eprintln!("no adapter: the zones are not exercised") };
    let view = |offset: (f64, f64)| View { viewport: crate::viewport::Viewport { scale: Some(1.0), offset }, size: (800.0, 600.0), full: None, coarse: false };
    let first = rendered(&engine, &negative, framed(), Some(view((0.0, 0.0))));
    let measured_once = engine.lock().unwrap().zoned();
    let panned = rendered(&engine, &negative, framed(), Some(view((120.0, 40.0))));
    assert_ne!(first.placed, panned.placed, "twin: the pan moved the picture");
    assert_eq!(engine.lock().unwrap().zoned(), measured_once, "a pan reads the zones kept");
    assert!(Arc::ptr_eq(first.zones.as_ref().unwrap(), panned.zones.as_ref().unwrap()));
    let mut moved = framed();
    moved.print.exposure += 0.5;
    let slid = rendered(&engine, &negative, moved, Some(view((120.0, 40.0))));
    assert_ne!(slid.zones.as_ref().unwrap().map, first.zones.as_ref().unwrap().map, "twin: the slider moved the zones");
    let undone = rendered(&engine, &negative, framed(), Some(view((120.0, 40.0))));
    assert_eq!(undone.zones.as_ref().unwrap().map, first.zones.as_ref().unwrap().map, "an Undo gives the same zones back");
}

#[test]
fn the_zones_past_the_print_s_lifted_ends_or_its_paper_s_are_out_of_reach() {
    let Some((engine, negative)) = ramp() else { return eprintln!("no adapter: the zones are not exercised") };
    let reach = |settings: PipelineSettings| rendered(&engine, &negative, settings, None).zones.expect("zones").reach;
    assert_eq!(reach(framed()), [true; ZONES], "pure ends reach every zone");
    let mut lifted = framed();
    (lifted.print.black_lift, lifted.print.white_lift) = (0.05, 0.2);
    let lifted = reach(lifted);
    assert_eq!(lifted.iter().filter(|r| !**r).count(), 4, "{lifted:?}");
    assert!(!lifted[2] && lifted[3] && lifted[9] && !lifted[10], "a black at 0.05 lies in zone III, a white at 0.8 in IX");
    // A paper profile's proof lays its own white, under the screen's: zone X is out of its reach, never a twin's pure ends.
    let dir = std::env::temp_dir().join(format!("oni-zones-paper-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("Pearl.icc");
    stand_in::write_stand_in(&file, "Pearl", 0.02, Some(stand_in::bluish()), false);
    engine.lock().unwrap().proof.wanted = Some(crate::proof::wanted(Space::Profile(OutputProfile::new(file.to_string_lossy())), false));
    let papered = reach(framed());
    assert!(!papered[10] && papered[9], "{papered:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_proof_asked_while_a_render_runs_leaves_its_zones_proofed_as_its_picture() {
    let Some((engine, negative)) = ramp() else { return eprintln!("no adapter: the zones are not exercised") };
    let dir = std::env::temp_dir().join(format!("oni-zones-asked-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("Pearl.icc");
    stand_in::write_stand_in(&file, "Pearl", 0.02, Some(stand_in::bluish()), false);
    let paper = crate::proof::wanted(Space::Profile(OutputProfile::new(file.to_string_lossy())), false);
    let mut e = engine.lock().unwrap();
    // The render begins unproofed; the paper is asked before its zones are measured, at the same settings.
    e.resident(&negative, &framed(), None).unwrap();
    e.proof.wanted = Some(paper);
    let zoned = e.zones(&negative, &framed(), Screen::DisplayP3).unwrap();
    assert_eq!(zoned.reach, [true; ZONES], "the zones are the unproofed picture's");
    // Twin: the next render takes the paper, its zones with it.
    e.resident(&negative, &framed(), None).unwrap();
    assert!(!e.zones(&negative, &framed(), Screen::DisplayP3).unwrap().reach[10]);
    drop(e);
    let _ = std::fs::remove_dir_all(&dir);
}
