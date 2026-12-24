//! A patch cut on a reduced decode: laid on every scan no finer than it, then made again whole from the same place.

use super::tests::textured;
use super::*;
use crate::render::{Decoded, Device, Engine, Linear};
use oni_settings::cg::Point;
use oni_settings::{ConversionMode, PipelineSettings};
use std::collections::HashSet;

const SIZE: (usize, usize) = (1600, 1200);

/// The mean of each two by two pixels, as LibRaw's half size reads a frame.
fn halved(pixels: &[[f32; 4]], (w, h): (usize, usize)) -> Vec<[f32; 4]> {
    (0..w / 2 * (h / 2))
        .map(|i| {
            let (x, y) = (i % (w / 2) * 2, i / (w / 2) * 2);
            std::array::from_fn(|c| [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(dx, dy)| pixels[(y + dy) * w + x + dx][c]).sum::<f32>() / 4.0)
        })
        .collect()
}

#[test]
fn a_patch_cut_on_the_half_decode_shows_there_and_the_whole_one_is_copied_from_its_place() {
    let Ok(device) = Device::open() else { return eprintln!("no adapter: the reduced patches are not exercised") };
    let caches = std::env::temp_dir().join(format!("oni-reduced-patches-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&caches);
    let engine = Engine::shared(&device);
    engine.lock().unwrap().caches = Some(caches.clone());
    let (w, h) = SIZE;
    let mut pixels = textured(w, h, 8);
    // Off the half decode's own grid.
    let (cx, cy) = (701usize, 503usize);
    for y in cy - 6..=cy + 6 {
        for x in cx - 6..=cx + 6 {
            pixels[y * w + x] = [0.01, 0.01, 0.01, 1.0];
        }
    }
    let scan = |pixels: Vec<[f32; 4]>, w: usize, h: usize| {
        let decoded = Decoded { linear: Linear { width: w, height: h, pixels }, full_width: SIZE.0 as f64, undeclared: None, seed: [0, 0] };
        engine.lock().unwrap().full(decoded).unwrap()
    };
    let (half, full) = (scan(halved(&pixels, SIZE), w / 2, h / 2), scan(pixels, w, h));
    let mut s = PipelineSettings::rest(ConversionMode::Negative, true);
    let at = |x: usize, y: usize| Point { x: x as f64 / w as f64, y: y as f64 / h as f64 };
    s.corrections = vec![Correction { radius: 16.0, ..Correction::new(vec![at(cx, cy), at(cx + 1, cy)]) }];
    let key = crate::patches::PatchKey::of(&s, &s.corrections[0]);
    // The darkest light left where the speck lies, on the scan reduced to `scale`.
    let left = |scan: &oni_graph::Source, scale: f64| {
        let framed = engine.lock().unwrap().framed_region((scan, scale), &s, |e| e).unwrap();
        let (px, py) = ((cx as f64 * scale) as usize, (cy as f64 * scale) as usize);
        (py - 3..=py + 3).flat_map(|y| (px - 3..=px + 3).map(move |x| (x, y))).map(|(x, y)| framed.pixels[y * framed.width + x][1]).fold(f32::INFINITY, f32::min)
    };
    assert!(left(&half, 0.5) < 0.05 && left(&full, 1.0) < 0.05, "the speck shows before any patch");
    let skip = || HashSet::new();
    let mut made = Vec::new();
    ensure_reduced(&engine, (&half, 0.5), &caches, &mut skip(), || Some(s.clone()), |one| made.push(one.expect("a reduced patch")));
    assert!(pending_reduced(&caches, &s, &skip()).is_empty() && pending(&caches, &s, &skip()) == [0], "the whole one is still to make");
    assert!(left(&half, 0.5) > 0.1, "healed on the half decode: {}", left(&half, 0.5));
    // Twin: too coarse for the whole scan, it is not laid there.
    assert!(left(&full, 1.0) < 0.05);
    ensure(&engine, &full, &caches, &mut skip(), || Some(s.clone()), |one| made.push(one.expect("the whole patch")));
    let [(_, fell_back, on_half), (_, _, on_full)] = made[..] else { panic!("{made:?}") };
    assert!(!fell_back && (on_half.0 - on_full.0).abs() * w as f64 <= 0.5 && (on_half.1 - on_full.1).abs() * h as f64 <= 0.5, "{on_half:?} then {on_full:?}");
    let whole = crate::patches::finest(&caches, key).expect("a patch");
    assert_eq!(whole.at, 1.0, "the finest is the whole decode's");
    assert!(left(&full, 1.0) > 0.1 && left(&half, 0.5) > 0.1, "healed on both");
    let _ = std::fs::remove_dir_all(&caches);
}
