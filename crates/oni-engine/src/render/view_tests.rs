//! The view at 100 %: the full frame's pixels one for one on the canvas, its size read on its own grid.
use super::*;
use oni_pipeline::geometry;
use oni_settings::frame::Geometry;

/// A turned frame cut off the preview's grid shows its full render at 100 % unstretched.
#[test]
fn at_a_hundred_percent_a_cut_frame_shows_its_full_pixels_one_for_one() {
    let Ok(device) = Device::open() else {
        eprintln!("no adapter: the view at 100 % is not exercised");
        return;
    };
    let mut engine = Engine::on(&device);
    let (fw, fh) = (1600usize, 1000usize);
    let gradient = |w: usize, h: usize| (0..w * h).map(|i| [0.2 + 0.5 * (i % w) as f32 / w as f32, 0.3, 0.4, 1.0]).collect::<Vec<_>>();
    let negative = engine.prepare(Decoded { linear: Linear { width: 400, height: 250, pixels: gradient(400, 250) }, full_width: fw as f64, undeclared: None, seed: [0, 0] }).unwrap();
    let full = engine.full(Decoded { linear: Linear { width: fw, height: fh, pixels: gradient(fw, fh) }, full_width: fw as f64, undeclared: None, seed: [0, 0] }).unwrap();
    let mut settings = PipelineSettings::rest(oni_settings::ConversionMode::Positive, true);
    // Turned, the left edge falls at 101 full pixels, 25.25 on the quarter preview, cut there a column wider.
    settings.geometry = Geometry { quarter_turns: 1, crop: oni_settings::cg::Rect::new(0.1003, 0.0, 0.8997, 1.0), ..Geometry::default() };
    let hundred = crate::viewport::Viewport { scale: Some(1.0), offset: (0.0, 0.0) };
    let view = View { viewport: hundred, size: (600.0, 400.0), full: Some(full), coarse: false, edit: false };
    let (source, placed) = engine.resident(&negative, &settings, Some(&view)).unwrap();
    let placed = placed.unwrap();
    let cut = geometry::extent(&settings.geometry, Rect::new(0, 0, fw as u32, fh as u32), 1.0);
    assert!(placed.at_full_resolution);
    assert_eq!(placed.full, (f64::from(cut.w), f64::from(cut.h)), "the full frame's size, as stage 0 cuts it");
    assert_eq!(negative.shown(&settings), placed.full, "the size a picture's zoom reasons on is the view's");
    let e = source.extent();
    assert_eq!((placed.width, placed.height), (f64::from(e.w), f64::from(e.h)), "each texel on one drawable pixel");
    // Twin: the size read off the preview's cut and scaled up stretches the full render past 1:1.
    let guessed = geometry::extent(&settings.geometry, Rect::new(0, 0, 400, 250), 0.25);
    assert_ne!(f64::from(guessed.w) * 4.0, placed.full.0);
    assert!((f64::from(guessed.w) * 4.0 - placed.full.0).abs() >= 1.0);
}

/// Compare's before holds the after's region at the after's place, which the canvas lays once for both.
#[test]
fn compares_before_holds_the_afters_region_under_a_crop_a_turn_and_a_look() {
    let Ok(device) = Device::open() else {
        eprintln!("no adapter: Compare's region is not exercised");
        return;
    };
    let mut engine = Engine::on(&device);
    let (fw, fh) = (1600usize, 1000usize);
    let gradient = |w: usize, h: usize| (0..w * h).map(|i| [0.2 + 0.5 * (i % w) as f32 / w as f32, 0.3, 0.4, 1.0]).collect::<Vec<_>>();
    let negative = engine.prepare(Decoded { linear: Linear { width: 400, height: 250, pixels: gradient(400, 250) }, full_width: fw as f64, undeclared: None, seed: [0, 0] }).unwrap();
    let full = engine.full(Decoded { linear: Linear { width: fw, height: fh, pixels: gradient(fw, fh) }, full_width: fw as f64, undeclared: None, seed: [0, 0] }).unwrap();
    let rest = PipelineSettings::rest(oni_settings::ConversionMode::Positive, true);
    let geometry = Geometry { quarter_turns: 1, crop: oni_settings::cg::Rect::new(0.1003, 0.05, 0.8, 0.9), ..Geometry::default() };
    let print = oni_settings::tone::Print { exposure: 0.8, ..rest.print };
    let live = PipelineSettings { geometry, print, ..rest };
    let hundred = crate::viewport::Viewport { scale: Some(1.0), offset: (0.0, 0.0) };
    let view = View { viewport: hundred, size: (600.0, 400.0), full: Some(full), coarse: false, edit: false };
    let (after, placed) = engine.resident(&negative, &live, Some(&view)).unwrap();
    assert!(placed.is_some_and(|p| !p.whole), "a part of the frame, as a pan shows it");
    let reference = oni_core::compare::reference(&live);
    assert_ne!(reference.print, live.print, "the before is another picture");
    let before = engine.before(&negative, Some(&reference), Some(&view)).unwrap().expect("a before");
    assert_eq!(before.extent(), after.extent(), "the after's region");
    assert_eq!(engine.resident(&negative, &reference, Some(&view)).unwrap().1, placed, "at the after's place");
    // Twin: a reference cropped otherwise holds another region at another place.
    let cropped = PipelineSettings { geometry: Geometry { crop: oni_settings::cg::Rect::new(0.3, 0.3, 0.2, 0.2), ..geometry }, ..reference };
    let other = engine.before(&negative, Some(&cropped), Some(&view)).unwrap().expect("a before");
    assert_ne!(other.extent(), after.extent());
    assert_ne!(engine.resident(&negative, &cropped, Some(&view)).unwrap().1, placed);
}

/// A pan within the region last rendered lays that render again where the view now puts it, nothing rendered; twin, a pan
/// past its margin renders the next region.
#[test]
fn a_short_pan_lays_the_last_render_again() {
    let Ok(device) = Device::open() else {
        eprintln!("no adapter: a pan's kept region is not exercised");
        return;
    };
    let mut engine = Engine::on(&device);
    let (fw, fh) = (1600usize, 1000usize);
    let gradient = |w: usize, h: usize| (0..w * h).map(|i| [0.2 + 0.5 * (i % w) as f32 / w as f32, 0.3, 0.4, 1.0]).collect::<Vec<_>>();
    let negative = engine.prepare(Decoded { linear: Linear { width: 400, height: 250, pixels: gradient(400, 250) }, full_width: fw as f64, undeclared: None, seed: [0, 0] }).unwrap();
    let full = engine.full(Decoded { linear: Linear { width: fw, height: fh, pixels: gradient(fw, fh) }, full_width: fw as f64, undeclared: None, seed: [0, 0] }).unwrap();
    let rest = PipelineSettings::rest(oni_settings::ConversionMode::Positive, true);
    let at = |x: f64| View { viewport: crate::viewport::Viewport { scale: Some(1.0), offset: (x, 0.0) }, size: (600.0, 400.0), full: Some(full.clone()), coarse: false, edit: false };
    // Where the image's own origin lands on the canvas, whatever region holds it.
    let origin = |s: &Source, p: Placed| p.x - f64::from(s.extent().x) * p.width / f64::from(s.extent().w);
    let (first, _) = engine.resident(&negative, &rest, Some(&at(0.0))).unwrap();
    let (kept, placed) = engine.resident(&negative, &rest, Some(&at(6.0))).unwrap();
    assert_eq!(kept.id(), first.id(), "the same render laid again");
    let (fresh, laid) = Engine::on(&device).resident(&negative, &rest, Some(&at(6.0))).unwrap();
    assert_ne!(fresh.extent(), kept.extent(), "a fresh render centres its region");
    assert!((origin(&kept, placed.unwrap()) - origin(&fresh, laid.unwrap())).abs() < 1e-6, "laid where a fresh render lies");
    // Twin: a pan past the margin renders the next region.
    let (moved, _) = engine.resident(&negative, &rest, Some(&at(200.0))).unwrap();
    assert_ne!(moved.id(), first.id());
    assert_ne!(moved.extent(), first.extent());
}
