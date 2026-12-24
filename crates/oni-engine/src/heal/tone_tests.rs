//! The copy's tone: a gain on each channel read on the band its feather shows, keeping its source's sharpness.

use super::tests::textured;
use super::*;
use oni_settings::cg::Point;

#[test]
fn a_gain_lifts_the_copy_to_its_surroundings_tone() {
    // The right half a step brighter: a copy taken from the left half is gained by the step.
    let (w, h) = (400usize, 300usize);
    let pixels: Vec<[f32; 4]> = (0..w * h).map(|i| { let v = if i % w >= 200 { 0.5 } else { 0.4 }; [v, v, v, 1.0] }).collect();
    let src = Region { x: 0, y: 0, width: w, height: h, pixels, frame_width: w as f64, frame_height: h as f64, awaited: Vec::new() };
    let destination = Rect { x: 250.0, y: 100.0, w: 60.0, h: 60.0 };
    let none = Rect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 };
    assert!((gain(&src, destination, Rect { x: 50.0, ..destination }, none)[0] - 1.25).abs() < 1e-5);
    // Twin: the same bands on one tone take no gain.
    assert!((gain(&src, destination, Rect { x: 320.0, ..destination }, none)[0] - 1.0).abs() < 1e-6);
}

/// A speck on a light band between darker grounds, a bar beside it that the copy's place lacks: the copy taken along
/// the band takes the band's tone, its gain read where its feather shows, the hole's counterpart left out on both sides.
#[test]
fn a_speck_on_a_light_band_takes_the_band_s_tone() {
    let (w, h) = (1200usize, 900usize);
    let grain = textured(w, h, 2);
    let pixels: Vec<[f32; 4]> = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            let ground = if (400..510).contains(&y) { 0.015 } else if (660..680).contains(&x) { 0.06 } else { 0.035 };
            let dust = (440..470).contains(&y) && (590..610).contains(&x);
            let v = if dust { 0.005 } else { ground * (0.75 + 0.25 * grain[i][0] / 0.4) };
            [v, v, v, 1.0]
        })
        .collect();
    let src = Region { x: 0, y: 0, width: w, height: h, pixels, frame_width: w as f64, frame_height: h as f64, awaited: Vec::new() };
    let c = Correction { radius: 20.0, ..Correction::new(vec![Point::new(600.0 / w as f64, 445.0 / h as f64), Point::new(600.0 / w as f64, 465.0 / h as f64)]) };
    let f = frame(&c, w as f64, h as f64, 1.0).expect("a stroke");
    let shifted = |r: Rect| Rect { x: r.x - 300.0, ..r };
    let band = Rect::up(corrections::patch_rect(&c, [0.0, 0.0, w as f64, h as f64]), h as f64);
    let along = gain(&src, band, shifted(band), f.hole)[0];
    assert!((along - 1.0).abs() < 0.015, "the copy along the band gained by {along}");
    // Twins: the wide ring reads the bar and the grounds, and the hole left out on one side alone reads its gap.
    let ring = context_ring(f.centre, f.hole, f.extent);
    let wide = gain(&src, ring, shifted(ring), f.hole)[0];
    assert!((wide - 1.0).abs() > 0.03, "the wide ring's gain went unseen: {wide}");
    let one_sided = masked_mean(&src, ring, f.hole).unwrap()[0] / src.mean(shifted(ring)).unwrap()[0];
    assert!((one_sided - 1.0).abs() > 0.03, "the one-sided hole went unseen: {one_sided}");
}

/// A speck on a ground twice as bright as any place its copy can come from: the patch keeps its source's sharpness,
/// grain and edges alike, along each axis, as the light's product it is; twin: the same tone added lifts it flat.
#[test]
fn a_copy_keeps_its_source_s_sharpness_along_each_axis() {
    let (w, h) = (1200usize, 900usize);
    let grain = textured(w, h, 2);
    let lit = |x: usize, y: usize| (540..660).contains(&x) && (390..510).contains(&y);
    let pixels: Vec<[f32; 4]> = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            let v = grain[i][0] * if lit(x, y) { 2.0 } else { 1.0 };
            [v, v * 0.9, v * 0.8, 1.0]
        })
        .collect();
    let src = Region { x: 0, y: 0, width: w, height: h, pixels, frame_width: w as f64, frame_height: h as f64, awaited: Vec::new() };
    let c = Correction { radius: 20.0, ..Correction::new(vec![Point::new(590.0 / w as f64, 440.0 / h as f64), Point::new(610.0 / w as f64, 460.0 / h as f64)]) };
    let patch = generate(&src, &c, w as f64, h as f64);
    let (dx, dy) = ((patch.offset.0 * w as f64).round() as i64, (patch.offset.1 * h as f64).round() as i64);
    let at = |i: usize| ((patch.rect[1] as i64 + (i / patch.width) as i64 + dy) as usize) * w + (patch.rect[0] as i64 + (i % patch.width) as i64 + dx) as usize;
    let source: Vec<[f32; 4]> = (0..patch.height * patch.width).map(|i| src.pixels[at(i)]).collect();
    let mean = |px: &[[f32; 4]]| px.iter().map(|p| f64::from(p[0])).sum::<f64>() / px.len() as f64;
    let added: Vec<[f32; 4]> = source.iter().map(|p| { let lift = (mean(&patch.pixels) - mean(&source)) as f32; [p[0] + lift, p[1], p[2], p[3]] }).collect();
    let energy = |px: &[[f32; 4]], (sx, sy): (usize, usize)| {
        let at = |col: usize, row: usize| f64::from(px[row * patch.width + col][0]).log10();
        let (mut sum, mut n) = (0.0, 0.0);
        for row in 1..patch.height - 1 {
            for col in 1..patch.width - 1 {
                sum += (at(col + sx, row + sy) - at(col - sx, row - sy)).abs();
                n += 1.0;
            }
        }
        sum / n
    };
    for axis in [(1, 0), (0, 1)] {
        let kept = energy(&patch.pixels, axis) / energy(&source, axis);
        assert!((kept - 1.0).abs() < 1e-3, "along {axis:?} the patch keeps {kept} of its source's sharpness");
        let flat = energy(&added, axis) / energy(&source, axis);
        assert!(flat < 0.8, "twin: the tone added keeps {flat} along {axis:?}");
    }
}
