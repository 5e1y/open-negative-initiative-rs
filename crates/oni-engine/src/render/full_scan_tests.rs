//! A digital photo's full scans are kept by their recipe and by their photo: Compare's before and the after each get
//! theirs at rest, and a photo left lets its scan under way go.

use super::*;

fn photo(engine: &mut Engine, grey: f32) -> (Negative, Source) {
    let (fw, fh) = (1200usize, 800usize);
    let gradient = |w: usize, h: usize| (0..w * h).map(|i| [grey + 0.5 * (i % w) as f32 / w as f32, 0.3, 0.4, 1.0]).collect::<Vec<_>>();
    let decoded = |w: usize, h: usize| Decoded { linear: Linear { width: w, height: h, pixels: gradient(w, h) }, full_width: fw as f64, undeclared: None, seed: [0, 0] };
    (engine.prepare(decoded(300, 200)).unwrap(), engine.full(decoded(fw, fh)).unwrap())
}

/// The neutral film with no halation: one GPU serves every check of the process, and a software adapter's wide glow
/// on full scans would hold the others' waits on it for minutes.
fn rest() -> PipelineSettings {
    let mut s = PipelineSettings::rest(oni_settings::ConversionMode::Digital, true).picking(oni_settings::VirtualStock::NEUTRAL);
    s.halation.amount = 0.0;
    s
}

/// Compare on a digital photo at 100 %, its grain moved from the before's: as the canvas does at rest, the after then
/// the before rendered and every band made, round after round, until both sides read their own full scan.
#[test]
fn compare_s_before_and_the_after_each_get_their_full_scan_at_rest() {
    let Ok(device) = Device::open() else { return eprintln!("no adapter: Compare's full scans are not exercised") };
    let mut engine = Engine::on(&device);
    let (negative, full) = photo(&mut engine, 0.2);
    let after = oni_core::knob::Knob::GrainAmount.set(&rest(), 0.3783);
    let at = View { viewport: crate::viewport::Viewport { scale: Some(1.0), offset: (0.0, 0.0) }, size: (600.0, 400.0), full: Some(full), coarse: false, edit: false };
    let mut sharp = None;
    for round in 0..6 {
        let (_, placed) = engine.resident(&negative, &after, Some(&at)).unwrap();
        engine.before(&negative, Some(&rest()), Some(&at)).unwrap();
        if round == 0 {
            assert!(engine.provisional(), "twin: the first rest has its full scans to make");
        }
        if placed.unwrap().at_full_resolution && !engine.provisional() {
            sharp = Some(round);
            break;
        }
        while engine.scan_band().unwrap() {}
    }
    assert!(sharp.is_some_and(|r| r <= 2), "both sides sharp within three rests: {sharp:?}");
}

/// A digital photo's full scan under way stops as another photo renders; twin, the photo itself rendered again keeps it.
#[test]
fn another_photo_rendered_lets_the_full_scan_under_way_go() {
    let Ok(device) = Device::open() else { return eprintln!("no adapter: the full scan under way is not exercised") };
    let mut engine = Engine::on(&device);
    let (a, full) = photo(&mut engine, 0.2);
    let at = View { viewport: crate::viewport::Viewport { scale: Some(1.0), offset: (0.0, 0.0) }, size: (600.0, 400.0), full: Some(full), coarse: false, edit: false };
    engine.resident(&a, &rest(), Some(&at)).unwrap();
    assert!(engine.scanning(), "A's full scan under way");
    engine.resident(&a, &rest(), Some(&at)).unwrap();
    assert!(engine.scanning(), "twin: A rendered again keeps its scan going");
    let (b, _) = photo(&mut engine, 0.4);
    engine.resident(&b, &PipelineSettings::default(), None).unwrap();
    assert!(!engine.scanning(), "B, a scanned negative, lets A's scan go");
}

