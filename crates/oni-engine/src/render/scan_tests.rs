//! A digital photo's scans: made once while its film holds, the full one a band at a time, a pan only reading them.

use super::*;

/// `now` one notch either side on each field a digital photo's scan holds, as the canvas makes them ahead at rest.
fn neighbours(now: &PipelineSettings) -> Vec<PipelineSettings> {
    use oni_core::knob::Knob;
    use oni_settings::effect_levels as l;
    let Some(film) = now.film() else { return vec![] };
    let scanned = [
        (Knob::FilmExposure, l::exposure()),
        (Knob::GrainAmount, l::grain(film.stock).to_vec()),
        (Knob::GrainSize, l::grain_size(film.stock).to_vec()),
        (Knob::HalationAmount, l::HALATION_AMOUNT.to_vec()),
        (Knob::HalationSize, l::HALATION_SIZE.to_vec()),
        (Knob::Bloom, l::bloom(film.stock).to_vec()),
    ];
    let mut out = vec![];
    for (k, levels) in scanned {
        let at = l::nearest(&levels, k.get(now));
        out.extend([at.checked_sub(1), Some(at + 1)].into_iter().flatten().filter_map(|i| levels.get(i)).map(|v| k.set(now, *v)));
    }
    out.truncate(AHEAD);
    out
}

/// A digital photo panned at 100 % and past it, the hand moving then resting each step, as the canvas drives it: its
/// scans are made once, and every pan only reads them; twin, a film effect moved makes them again.
#[test]
fn a_pan_on_a_digital_photo_reads_its_scans_and_makes_none() {
    let Ok(device) = Device::open() else { return eprintln!("no adapter: the pan's scans are not exercised") };
    let mut engine = Engine::on(&device);
    let (fw, fh) = (1600usize, 1000usize);
    let gradient = |w: usize, h: usize| (0..w * h).map(|i| [0.2 + 0.5 * (i % w) as f32 / w as f32, 0.3, 0.4, 1.0]).collect::<Vec<_>>();
    let decoded = |w: usize, h: usize| Decoded { linear: Linear { width: w, height: h, pixels: gradient(w, h) }, full_width: fw as f64, undeclared: None, seed: [0, 0] };
    let negative = engine.prepare(decoded(400, 250)).unwrap();
    let full = engine.full(decoded(fw, fh)).unwrap();
    let rest = PipelineSettings::rest(oni_settings::ConversionMode::Digital, true).picking(oni_settings::VirtualStock::NEUTRAL);
    let size = (600.0, 400.0);
    let at = |scale: f64, x: f64, coarse: bool| View { viewport: crate::viewport::Viewport { scale: Some(scale), offset: (x, 0.0) }, size, full: Some(full.clone()), coarse, edit: false };
    // The render thread's order: a gesture's render on the preview's scan, then the sharp one once the hand rests, the full
    // scan made a band at a time before the render it sharpens.
    let step = |engine: &mut Engine, scale: f64, x: f64| {
        engine.resident(&negative, &rest, Some(&at(scale, x, true))).unwrap();
        engine.resident(&negative, &rest, Some(&at(scale, x, false))).unwrap();
        while engine.scan_band().unwrap() {}
        let (_, placed) = engine.resident(&negative, &rest, Some(&at(scale, x, false))).unwrap();
        assert!(placed.unwrap().at_full_resolution && !engine.provisional(), "sharp on the full scan once it is made");
        let _ = engine.inputs(&negative, &rest, false, [true; 2]);
        // At rest the notches beside are made ahead, as the render thread does while no job waits.
        for notch in neighbours(&rest) {
            engine.preload(&negative, &notch).unwrap();
        }
    };
    step(&mut engine, 1.0, 0.0);
    let made = engine.scans_made();
    assert_eq!(made, 2, "the preview's scan and the full one, made once");
    for (i, (scale, x)) in [(1.0, 40.0), (1.0, 120.0), (2.0, 120.0), (2.0, -80.0), (4.0, 10.0), (1.0, 0.0)].into_iter().enumerate() {
        step(&mut engine, scale, x);
        assert_eq!(engine.scans_made(), made, "pan {i} at {scale}× made no scan");
    }
    // Twin: a film effect moved is another scan, preview and full.
    let grain = oni_core::knob::Knob::GrainAmount.set(&rest, 0.3783);
    engine.resident(&negative, &grain, Some(&at(1.0, 0.0, false))).unwrap();
    assert!(engine.scanning(), "twin: a film effect moved starts its full scan again");
    while engine.scan_band().unwrap() {}
    assert!(engine.scans_made() > made, "twin: and makes it");
}

/// A digital photo's full scan is made a band at a time, a pan asked between two bands drawn at once from the preview's
/// scan while the full one goes on; twin, its last band laid, the sharp render reads the full scan.
#[test]
fn a_full_scan_is_made_a_band_at_a_time_and_a_pan_between_reads_the_preview() {
    let Ok(device) = Device::open() else { return eprintln!("no adapter: the full scan's bands are not exercised") };
    let mut engine = Engine::on(&device);
    let (fw, fh) = (3000usize, 2000usize);
    let gradient = |w: usize, h: usize| (0..w * h).map(|i| [0.2 + 0.5 * (i % w) as f32 / w as f32, 0.3, 0.4, 1.0]).collect::<Vec<_>>();
    let decoded = |w: usize, h: usize| Decoded { linear: Linear { width: w, height: h, pixels: gradient(w, h) }, full_width: fw as f64, undeclared: None, seed: [0, 0] };
    let negative = engine.prepare(decoded(750, 500)).unwrap();
    let full = engine.full(decoded(fw, fh)).unwrap();
    let mut rest = PipelineSettings::rest(oni_settings::ConversionMode::Digital, true).picking(oni_settings::VirtualStock::NEUTRAL);
    (rest.halation.amount, rest.halation.size) = (0.31, 200.0);
    let at = |x: f64, coarse: bool| View { viewport: crate::viewport::Viewport { scale: Some(1.0), offset: (x, 0.0) }, size: (600.0, 400.0), full: Some(full.clone()), coarse, edit: false };
    let (_, placed) = engine.resident(&negative, &rest, Some(&at(0.0, false))).unwrap();
    assert!(!placed.unwrap().at_full_resolution && engine.provisional() && engine.scanning(), "the rest starts the full scan and shows the preview's");
    let made = engine.scans_made();
    let mut bands = 1u32;
    while engine.scan_band().unwrap() {
        bands += 1;
        let (_, placed) = engine.resident(&negative, &rest, Some(&at(10.0 * f64::from(bands), true))).unwrap();
        assert!(!placed.unwrap().at_full_resolution && engine.scanning(), "band {bands}: a pan reads the preview's scan, the full one still under way");
        assert_eq!(engine.scans_made(), made, "band {bands}: no scan made whole meanwhile");
    }
    assert!(bands as usize >= fw * fh / 1_000_000, "a band of at most a million pixels at a time: {bands} bands");
    let (_, placed) = engine.resident(&negative, &rest, Some(&at(0.0, false))).unwrap();
    assert!(placed.unwrap().at_full_resolution && !engine.provisional() && engine.scans_made() == made + 1, "twin: its last band laid, the render reads it");
}

/// A digital photo panned at 100 % with halation costs the GPU what it costs with none once its scans and the notches
/// ahead are made: finding a scan draws nothing, its glow included; twin, a halation notch the hand asks is drawn.
#[test]
fn a_pan_with_halation_draws_what_a_pan_with_none_does() {
    let Ok(device) = Device::open() else { return eprintln!("no adapter: a pan's cost with halation is not exercised") };
    let (fw, fh) = (1600usize, 1000usize);
    let gradient = |w: usize, h: usize| (0..w * h).map(|i| [0.2 + 0.5 * (i % w) as f32 / w as f32, 0.3, 0.4, 1.0]).collect::<Vec<_>>();
    let decoded = |w: usize, h: usize| Decoded { linear: Linear { width: w, height: h, pixels: gradient(w, h) }, full_width: fw as f64, undeclared: None, seed: [0, 0] };
    let halo = PipelineSettings::rest(oni_settings::ConversionMode::Digital, true).picking(oni_settings::VirtualStock::of("kodak-portra-800"));
    let none = PipelineSettings { halation: oni_settings::blocks::Halation { amount: 0.0, ..halo.halation }, ..halo.clone() };
    assert!(oni_pipeline::halation::lays(&halo) && !oni_pipeline::halation::lays(&none));
    // The render thread's order at each step: the gesture's render, the sharp one, the full scan's bands, the notches ahead.
    let pan = |s: &PipelineSettings| -> (u64, Engine, Negative, Source) {
        let mut engine = Engine::on(&device);
        let negative = engine.prepare(decoded(400, 250)).unwrap();
        let full = engine.full(decoded(fw, fh)).unwrap();
        let step = |engine: &mut Engine, s: &PipelineSettings, x: f64| {
            let at = |coarse| View { viewport: crate::viewport::Viewport { scale: Some(1.0), offset: (x, 0.0) }, size: (600.0, 400.0), full: Some(full.clone()), coarse, edit: false };
            engine.resident(&negative, s, Some(&at(true))).unwrap();
            engine.resident(&negative, s, Some(&at(false))).unwrap();
            while engine.scan_band().unwrap() {}
            engine.resident(&negative, s, Some(&at(false))).unwrap();
            for notch in neighbours(s) {
                engine.preload(&negative, &notch).unwrap();
            }
        };
        step(&mut engine, s, 0.0);
        let before = engine.stats().pixels;
        for x in [40.0, 120.0, 200.0, 80.0] {
            step(&mut engine, s, x);
        }
        let drawn = engine.stats().pixels - before;
        (drawn, engine, negative, full)
    };
    let ((with, mut engine, negative, full), (without, ..)) = (pan(&halo), pan(&none));
    println!("four pan steps at 100 %: {with} pixels drawn with halation, {without} with none");
    assert!((with as f64) <= without as f64 * 1.02 + 1e4, "a pan with halation drew {with} pixels, with none {without}");
    // Twin: a halation notch the hand asks is a scan made, its glow drawn, which the same count sees.
    let notch = oni_core::knob::Knob::HalationAmount.set(&halo, halo.halation.amount * 2.0);
    let before = engine.stats().pixels;
    let at = View { viewport: crate::viewport::Viewport { scale: Some(1.0), offset: (0.0, 0.0) }, size: (600.0, 400.0), full: Some(full), coarse: false, edit: false };
    engine.resident(&negative, &notch, Some(&at)).unwrap();
    assert!(engine.stats().pixels - before > with.max(1) * 2, "twin: a notch asked is drawn");
}
