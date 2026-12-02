use super::*;
use oni_settings::cg::Point;

const BASE: [f32; 3] = [0.42, 0.36, 0.3];
const WIDE: usize = 1500;
const HIGH: usize = 300;

/// Where the scratch runs, in pixels of the scan.
fn row(x: f64) -> f64 {
    150.0 + x * 0.006
}

/// A grained scan, bare film for its first 130 columns then silver, clean and with a scratch laid from end to end.
fn scans() -> (Vec<[f32; 4]>, Vec<[f32; 4]>) {
    let mut state = 11u64;
    let mut draw = || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (state >> 33) as f64 / f64::from(1u32 << 31) - 0.5
    };
    let (mut clean, mut hurt) = (Vec::new(), Vec::new());
    for y in 0..HIGH {
        for x in 0..WIDE {
            let (silver, grain) = if x < 130 { (0.0, 0.02) } else { (1.4 + 0.2 * (x as f64 / 200.0).sin(), 0.15) };
            let density = silver + grain * (draw() + draw() + draw());
            let d = y as f64 + 0.5 - row(x as f64 + 0.5);
            let left = density - 0.25 * (-d * d / 2.0).exp() * density.max(0.0);
            let at = |density: f64| [0, 1, 2].map(|c| BASE[c] * (-density).exp() as f32);
            let ([a, b, c], [r, g, l]) = (at(density), at(left));
            clean.push([a, b, c, 1.0]);
            hurt.push([r, g, l, 1.0]);
        }
    }
    (clean, hurt)
}

fn scratch() -> Scratch {
    let steps = (WIDE as f64 / Scratch::STEP) as usize;
    let at = |i: usize| i as f64 * WIDE as f64 / steps as f64;
    Scratch::new((0..=steps).map(|i| Point::new(at(i) / WIDE as f64, row(at(i)) / HIGH as f64)).collect(), BASE)
}

/// `scan`, `wide` across, cut to the window, as the engine reads it back.
fn read(scan: &[[f32; 4]], wide: usize, [x, y, w, h]: [u32; 4]) -> Vec<[f32; 4]> {
    (y..y + h).flat_map(|r| (x..x + w).map(move |c| (r, c))).map(|(r, c)| scan[r as usize * wide + c as usize]).collect()
}

/// Each part's patch copied over `scan`; the pixels two patches hold differently are counted.
fn laid(scan: &[[f32; 4]], size: (usize, usize), parts: &[Part]) -> (Vec<[f32; 4]>, Vec<bool>, usize) {
    let (mut out, mut held, mut apart) = (scan.to_vec(), vec![false; scan.len()], 0);
    for part in parts {
        let [x, y, w, h] = corrections::patch_rect(&part.correction, [0.0, 0.0, size.0 as f64, size.1 as f64]).map(|v| v as usize);
        assert_eq!((part.width as usize, part.height as usize, part.pixels.len()), (w, h, w * h));
        for (k, p) in part.pixels.iter().enumerate() {
            let at = (y + k / w) * size.0 + x + k % w;
            apart += usize::from(held[at] && out[at] != *p);
            (out[at], held[at]) = (*p, true);
        }
    }
    (out, held, apart)
}

fn made(scratch: &Scratch, scan: &[[f32; 4]], size: (usize, usize)) -> Option<Vec<Part>> {
    let full = (size.0 as f64, size.1 as f64);
    let window = window(scratch, full).expect("a path");
    patches(scratch, full, window, read(scan, size.0, window))
}

/// What shows as a line on the film: the mean log light over the path's three rows, off the clean scan's.
fn line(scan: &[[f32; 4]], clean: &[[f32; 4]]) -> f64 {
    let off = |x: usize| (-1i32..=1).map(|o| ((row(x as f64 + 0.5) as i32 + o) as usize) * WIDE + x).map(|i| f64::from(scan[i][1] / clean[i][1]).ln()).sum::<f64>() / 3.0;
    let runs: Vec<f64> = (140..WIDE).collect::<Vec<_>>().chunks_exact(15).map(|c| c.iter().map(|&x| off(x)).sum::<f64>() / 15.0).collect();
    (runs.iter().map(|r| r * r).sum::<f64>() / runs.len() as f64).sqrt()
}

#[test]
fn a_scratchs_patches_repair_it_meet_with_no_seam_and_hold_the_scan_elsewhere() {
    let (clean, hurt) = scans();
    let parts = made(&scratch(), &hurt, (WIDE, HIGH)).unwrap();
    assert_eq!(parts.len(), 4);
    let (out, held, apart) = laid(&hurt, (WIDE, HIGH), &parts);
    let (before, after) = (line(&hurt, &clean), line(&out, &clean));
    assert!(before > 0.2 && after < before / 5.0, "{before} to {after}");
    assert_eq!(apart, 0, "two patches disagree on a pixel");
    // Off the path by more than the repair's reach, and on bare film, every pixel is the scan's to the bit.
    let mut moved = 0;
    for (i, (a, b)) in hurt.iter().zip(&out).enumerate() {
        let (x, d) = (i % WIDE, (i / WIDE) as f64 + 0.5 - row((i % WIDE) as f64 + 0.5));
        if d.abs() > 4.6 || x < 120 {
            assert_eq!(a, b, "column {x}, {d:.1} off");
        } else {
            moved += usize::from(a != b);
        }
    }
    assert!(moved > 5000, "{moved}");
    // The brush's feather lies on pixels a patch holds: three rows past the radius.
    assert!((140..WIDE - 20).all(|x| (-14i32..=14).all(|o| held[(row(x as f64) as i32 + o) as usize * WIDE + x])));
    // Twin: repaired part by part, the pieces are cut elsewhere and the overlaps disagree.
    let whole = scratch();
    let alone: Vec<Part> = whole.parts().flat_map(|p| made(&Scratch { id: whole.id, path: p.stroke.clone(), base: BASE }, &hurt, (WIDE, HIGH)).into_iter().flatten()).collect();
    assert!(laid(&hurt, (WIDE, HIGH), &alone).2 > 0);
}

#[test]
fn a_scratch_across_the_film_or_drawn_backwards_is_repaired_as_one_along_it() {
    let (_, hurt) = scans();
    let along = scratch();
    let (want, ..) = laid(&hurt, (WIDE, HIGH), &made(&along, &hurt, (WIDE, HIGH)).unwrap());
    let backwards = Scratch { path: along.path.iter().rev().copied().collect(), ..along.clone() };
    let (got, ..) = laid(&hurt, (WIDE, HIGH), &made(&backwards, &hurt, (WIDE, HIGH)).unwrap());
    assert_eq!(got, want, "backwards");
    let turn = |v: &[[f32; 4]], wide: usize| -> Vec<[f32; 4]> { (0..wide).flat_map(|x| (0..v.len() / wide).map(move |y| (x, y))).map(|(x, y)| v[y * wide + x]).collect() };
    let across = Scratch { path: along.path.iter().map(|p| Point::new(p.y, p.x)).collect(), ..along };
    let (got, ..) = laid(&turn(&hurt, WIDE), (HIGH, WIDE), &made(&across, &turn(&hurt, WIDE), (HIGH, WIDE)).unwrap());
    assert_eq!(turn(&got, HIGH), want, "across");
    // Twin: left as scanned, it is not the repair.
    assert_ne!(hurt, want);
}

#[test]
fn a_scratch_that_cannot_be_measured_makes_no_patch() {
    let (_, hurt) = scans();
    let one = scratch();
    assert!(made(&Scratch { base: [1e-4; 3], ..one.clone() }, &hurt, (WIDE, HIGH)).is_none(), "film brighter than its base");
    let doubled = Scratch { path: vec![one.path[0], one.path[5], one.path[3], one.path[9]], ..one.clone() };
    assert!(made(&doubled, &hurt, (WIDE, HIGH)).is_none(), "a path that turns back");
    assert!(window(&Scratch { path: vec![one.path[0]], ..one.clone() }, (WIDE as f64, HIGH as f64)).is_none(), "a point");
    // Twin: one channel with no base of its own is left as scanned, and the others are repaired.
    let parts = made(&Scratch { base: [BASE[0], BASE[1], 1e-4], ..one }, &hurt, (WIDE, HIGH)).unwrap();
    let (out, ..) = laid(&hurt, (WIDE, HIGH), &parts);
    assert!(out.iter().zip(&hurt).all(|(a, b)| a[2] == b[2]) && out.iter().zip(&hurt).any(|(a, b)| a[1] != b[1]));
}

#[test]
fn the_pipeline_lays_a_scratch_at_every_scale_as_its_repair_and_the_dust_over_it() {
    use oni_graph::{Image, Source};
    use oni_pipeline::{Inputs, Pipeline};
    use oni_settings::PipelineSettings;
    let Some(mut g) = crate::render::graph() else {
        println!("SKIPPED the_pipeline_lays_a_scratch_at_every_scale_as_its_repair_and_the_dust_over_it: no GPU");
        return;
    };
    let (_, hurt) = scans();
    let one = scratch();
    let parts = made(&one, &hurt, (WIDE, HIGH)).unwrap();
    let (repaired, ..) = laid(&hurt, (WIDE, HIGH), &parts);
    let sources: Vec<(oni_settings::id::Id, Source)> = parts.iter().map(|p| (p.correction.id, g.upload(p.width, p.height, &p.pixels).unwrap())).collect();
    let (scan, whole) = (g.upload(WIDE as u32, HIGH as u32, &hurt).unwrap(), g.upload(WIDE as u32, HIGH as u32, &repaired).unwrap());
    let s = PipelineSettings { scratches: vec![one], ..PipelineSettings::default() };
    let mut pipeline = Pipeline::new();
    // The largest share two pictures differ by, in light, over the rows the repair reaches.
    let apart = |a: &[[f32; 4]], b: &[[f32; 4]], wide: usize, scale: f64| {
        let near = |i: &usize| ((i / wide) as f64 + 0.5 - row(((i % wide) as f64 + 0.5) / scale) * scale).abs() < (4.5 * scale).max(1.0);
        (0..a.len()).filter(near).map(|i| (a[i][1] / b[i][1] - 1.0).abs()).fold(0.0f32, f32::max)
    };
    for (scale, most) in [(1.0, 1e-3), (1.0 / 3.0, 5e-3)] {
        let wide = (WIDE as f64 * scale).round() as usize;
        let shown = |source: &Source| if scale == 1.0 { Image::new(source) } else { Image::new(source).lanczos(scale) };
        let inputs = Inputs { patches: sources.iter().map(|(id, p)| (*id, p)).collect(), ..Inputs::default() };
        let image = pipeline.patched(&mut g, shown(&scan), &s, scale, &inputs).unwrap();
        let mut read = |image: &Image| g.render(image, image.extent(), None).unwrap();
        let (got, want, before) = (read(&image), read(&shown(&whole)), read(&shown(&scan)));
        assert!(apart(&got, &want, wide, scale) < most, "scale {scale}: {}", apart(&got, &want, wide, scale));
        // Twin: the scan as it was is far from its repair at the same scale.
        assert!(apart(&before, &want, wide, scale) > 20.0 * most, "scale {scale}: {}", apart(&before, &want, wide, scale));
    }
    // On every framing the repair lies on its scratch, as the repaired scan framed alike shows it.
    let full = (WIDE as f64, HIGH as f64);
    let crop = oni_settings::cg::Rect::new(0.15, 0.2, 0.7, 0.6);
    let cropped = oni_settings::frame::Geometry { crop, ..Default::default() };
    let (mut turned, mut mirrored) = (cropped, cropped);
    turned.rotate(1, full);
    mirrored.mirror();
    for (name, geometry) in [("cropped", cropped), ("turned", turned), ("mirrored", mirrored), ("tilted", cropped.straightened(3.0, full))] {
        let inputs = Inputs { patches: sources.iter().map(|(id, p)| (*id, p)).collect(), ..Inputs::default() };
        let mut framed = |source: &Source, s: &PipelineSettings| {
            let image = pipeline.framed(&mut g, Image::new(source), &PipelineSettings { geometry, ..s.clone() }, 1.0, &inputs).unwrap();
            g.render(&image, image.extent(), None).unwrap()
        };
        let bare = PipelineSettings { scratches: vec![], ..s.clone() };
        let (got, want, before) = (framed(&scan, &s), framed(&whole, &bare), framed(&scan, &bare));
        let off = |a: &[[f32; 4]]| a.iter().zip(&want).map(|(a, b)| (a[1] - b[1]).abs()).fold(0.0f32, f32::max);
        assert!(got.len() == want.len() && off(&got) < 1e-3, "{name}: {}", off(&got));
        // Twin: the same framing of the scan as it was holds the scratch.
        assert!(off(&before) > 0.01, "{name}: {}", off(&before));
    }
    // A speck healed on the scratch lies over its repair.
    let dust = Correction { radius: 12.0, ..Correction::new(vec![Point::new(700.5 / WIDE as f64, row(700.5) / HIGH as f64)]) };
    let [_, _, w, h] = corrections::patch_rect(&dust, [0.0, 0.0, WIDE as f64, HIGH as f64]).map(|v| v as u32);
    let patch = g.upload(w, h, &vec![[0.9, 0.9, 0.9, 1.0]; (w * h) as usize]).unwrap();
    let mut inputs = Inputs { patches: sources.iter().map(|(id, p)| (*id, p)).collect(), ..Inputs::default() };
    inputs.patches.insert(dust.id, &patch);
    let at = row(700.5) as usize * WIDE + 700;
    let mut centre = |s: &PipelineSettings| {
        let image = pipeline.patched(&mut g, Image::new(&scan), s, 1.0, &inputs).unwrap();
        g.render(&image, image.extent(), None).unwrap()[at][1]
    };
    let both = PipelineSettings { corrections: vec![dust], ..s.clone() };
    assert!((centre(&both) - 0.9).abs() < 1e-3, "{}", centre(&both));
    // Twin: without the speck's patch the repair shows there.
    assert!((centre(&s) / repaired[at][1] - 1.0).abs() < 1e-3 && repaired[at][1] < 0.5);
}

#[test]
fn a_base_picked_since_keeps_a_scratchs_patches_and_another_reading_makes_others() {
    use oni_pipeline::corrections::PatchKey;
    use oni_settings::frame::RollReference;
    use oni_settings::{ConversionMode, PipelineSettings};
    let one = scratch();
    let roll = |base| RollReference { id: oni_settings::id::Id::new(), stops: [0.2; 3], black: [0.2; 3], white: [0.6; 3], base: Some(base), median: None, awaiting_base: false };
    let s = PipelineSettings { scratches: vec![one.clone()], roll_reference: Some(roll([0.2; 3])), ..PipelineSettings::rest(ConversionMode::Negative, true) };
    let keys = |s: &PipelineSettings| one.parts().map(|part| PatchKey::of(s, &part)).collect::<Vec<_>>();
    let picked = PipelineSettings { roll_reference: Some(roll([0.3; 3])), ..s.clone() };
    assert_eq!(keys(&picked), keys(&s));
    assert_eq!(picked.scratches[0].base, s.scratches[0].base, "measured against the base it was repaired on");
    let cleared = PipelineSettings { clear_film: Some([0.5; 3]), ..s.clone() };
    assert_eq!(keys(&cleared), keys(&s), "a clear film picked since");
    // Twin: a decode read another way is another scan, whose patches are its own.
    let read = PipelineSettings { source_encoding: Some(oni_settings::SourceEncoding::Linear), decoded_from_mosaic: false, ..s.clone() };
    assert!(keys(&read).iter().zip(keys(&s)).all(|(a, b)| *a != b));
}

#[test]
fn a_path_or_a_base_a_damaged_sidecar_lays_is_never_read() {
    let one = scratch();
    let size = (WIDE as f64, HIGH as f64);
    // Its last part far past the scan's right edge, which cutting the patches read past the window for.
    let mut past = one.path.clone();
    past.extend((1..=10).map(|i| Point::new(1e6 * f64::from(i), 0.5)));
    assert!(window(&Scratch { path: past, ..one.clone() }, size).is_none());
    for off in [Point::new(-0.1, 0.5), Point::new(0.5, 1.2)] {
        assert!(window(&Scratch { path: vec![one.path[0], off], ..one.clone() }, size).is_none(), "{off:?}");
    }
    for base in [f32::INFINITY, 0.0, f32::NAN] {
        assert!(window(&Scratch { base: [base, 0.4, 0.4], ..one.clone() }, size).is_none(), "{base}");
    }
    // Twin: the path a trace lays, edge to edge, on a base of light, is read.
    assert!(window(&one, size).is_some() && one.path[0].x == 0.0 && one.path[one.path.len() - 1].x == 1.0);
}
