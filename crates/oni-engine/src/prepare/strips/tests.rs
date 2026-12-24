use super::*;

/// A strip of colour negative in a holder: `frames` pictures `wide` by 24 with 2 between them, ten pixels a millimetre of 35 mm
/// film in shares of `s`, its perforations lit, a picture's scene told by `scene(frame, x, y)` as a density.
fn strip_of(frames: usize, wide: f32, s: f32, scene: impl Fn(usize, f32, f32) -> f32) -> (Vec<[f32; 3]>, usize, usize) {
    let (gap, lead, around) = (2.0, 3.0, 4.0);
    let long = lead * 2.0 + frames as f32 * (wide + gap) - gap;
    let (w, h) = (((long + around * 2.0) * s) as usize, ((35.0 + around * 2.0) * s) as usize);
    let base = [0.55, 0.25, 0.12];
    let lights = (0..w * h).map(|i| {
        let (x, y) = ((i % w) as f32 / s - around, (i / w) as f32 / s - around);
        if x < 0.0 || y < 0.0 || x >= long || y >= 35.0 {
            return [0.001; 3];
        }
        if ((2.0..4.8).contains(&y) || (30.2..33.0).contains(&y)) && x.rem_euclid(4.75) < 1.98 {
            return [1.0; 3];
        }
        let along = x - lead;
        let frame = (along / (wide + gap)).floor();
        let at = along - frame * (wide + gap);
        let held = along >= 0.0 && (frame as usize) < frames && at < wide && (5.5..29.5).contains(&y);
        let d = if held { scene(frame as usize, at / wide, (y - 5.5) / 24.0) } else { 0.0 };
        base.map(|v| v * 10f32.powf(-d))
    });
    (lights.collect(), w, h)
}

/// A scene with something of everything: a sky, a dark ground, a lighter thing standing in it.
fn scene(frame: usize, x: f32, y: f32) -> f32 {
    let sky = 0.9 - y * 0.5 + (frame as f32 * 1.7 + x * 9.0).sin() * 0.12;
    if (x - 0.3 - frame as f32 * 0.05).abs() < 0.08 && y > 0.3 { 0.18 } else { sky.max(0.2) }
}

fn near(a: &Frame, b: &Frame, by: f64) -> bool {
    [a.left - b.left, a.top - b.top, a.right - b.right, a.bottom - b.bottom].iter().all(|d| d.abs() < by)
}

#[test]
fn a_strip_parts_into_its_frames_each_on_its_edges() {
    let (lights, w, h) = strip_of(5, 36.0, 6.0, scene);
    let found = read(&lights, w, h).unwrap().alone();
    assert_eq!(found.len(), 5, "{found:?}");
    let (long, tall) = (w as f64 / 6.0, h as f64 / 6.0);
    for (i, f) in found.iter().enumerate() {
        let left = 7.0 + i as f64 * 38.0;
        let truth = Frame { left: left / long, top: 9.5 / tall, right: (left + 36.0) / long, bottom: 33.5 / tall };
        assert!(near(f, &truth, 0.012), "frame {i}: {f:?} for {truth:?}");
        // Twin: the next frame's place is no match.
        assert!(!near(f, &Frame { left: truth.left + 38.0 / long, ..truth }, 0.012));
    }
}

#[test]
fn two_half_frames_part_and_one_picture_as_long_does_not() {
    let (lights, w, h) = strip_of(2, 18.0, 16.0, scene);
    assert_eq!(read(&lights, w, h).unwrap().alone().len(), 2);
    // Twin: the same film exposed once, a bare upright standing in the middle of its scene under a sky.
    let (lights, w, h) = strip_of(1, 38.0, 16.0, |_, x, y| if (x - 0.5).abs() < 0.03 && y > 0.3 { 0.0 } else { scene(0, x, y) });
    let one = read(&lights, w, h).unwrap();
    assert!(one.alone().is_empty(), "{:?}", one.alone());
}

#[test]
fn a_strip_standing_up_or_seen_by_the_lamp_round_it_parts_as_well() {
    let (lights, w, h) = strip_of(4, 36.0, 6.0, scene);
    let turned: Vec<[f32; 3]> = (0..w * h).map(|i| lights[(i % h) * w + i / h]).collect();
    let up = read(&turned, h, w).unwrap().alone();
    assert_eq!(up.len(), 4);
    assert!(up.windows(2).all(|p| p[0].top < p[1].top && (p[0].left - p[1].left).abs() < 0.02), "one under the other");
    // A pinkish lamp under its ceiling in place of the holder: lighter than the film, never taken for it.
    let lit: Vec<[f32; 3]> = lights.iter().map(|p| if p[0] < 0.01 || p[0] > 0.9 { [0.85, 0.62, 0.55] } else { *p }).collect();
    assert_eq!(read(&lit, w, h).unwrap().alone().len(), 4);
}

#[test]
fn a_roll_s_doubtful_scan_is_read_as_its_others_are() {
    // Frames bare along the edges that face each other: nothing parts them but the roll they lie in.
    let pale = |f: usize, x: f32, y: f32| if (f == 0) == (x > 0.45) { 0.0 } else { scene(f, x, y) };
    let sure: Vec<Strips> = (0..3).map(|i| strip_of(2, 18.0, 16.0, move |f, x, y| scene(f + i, x, y))).map(|(l, w, h)| read(&l, w, h).unwrap()).collect();
    let (lights, w, h) = strip_of(2, 18.0, 16.0, pale);
    let doubtful = read(&lights, w, h).unwrap();
    assert!(doubtful.alone().is_empty(), "twin: alone it stays whole");
    let scans: Vec<&Strips> = sure.iter().chain([&doubtful]).collect();
    let told = shared(&scans).expect("three of four say the same format");
    assert_eq!(doubtful.views(Some(told)).len(), 2);
}
