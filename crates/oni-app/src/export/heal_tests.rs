//! A file written heals every stroke, its patch made on the frame's whole decode when none is on disk.

use super::*;
use crate::render::{Decoded, Engine, Laid, Linear};
use oni_export::{Failure, Image};
use oni_settings::cg::Point;
use oni_settings::frame::Correction;
use oni_settings::id::Id;

const W: usize = 256;
const H: usize = 192;

/// Noise smoothed over 9 pixels at a photograph's contrast, a bright speck of 5 pixels at its centre.
fn specked() -> Vec<[f32; 4]> {
    let hash = |x: usize, y: usize| {
        let mut v = (x as u32).wrapping_mul(73_856_093) ^ (y as u32).wrapping_mul(19_349_663);
        v ^= v >> 13;
        v = v.wrapping_mul(1_274_126_177);
        (v >> 8) as f32 / 16_777_216.0
    };
    let r = 4usize;
    let mut pixels: Vec<[f32; 4]> = (0..W * H)
        .map(|i| {
            let (x, y) = (i % W, i / W);
            let (mut sum, mut n) = (0.0, 0.0);
            for yy in y.saturating_sub(r)..(y + r + 1).min(H) {
                for xx in x.saturating_sub(r)..(x + r + 1).min(W) {
                    sum += hash(xx, yy);
                    n += 1.0;
                }
            }
            let v = 0.3 + 0.3 * (sum / n - 0.5);
            [v, v * 0.9, v * 0.8, 1.0]
        })
        .collect();
    for y in H / 2 - 2..=H / 2 + 2 {
        for x in W / 2 - 2..=W / 2 + 2 {
            pixels[y * W + x] = [0.95, 0.95, 0.95, 1.0];
        }
    }
    pixels
}

fn decoded() -> Decoded {
    Decoded { linear: Linear { width: W, height: H, pixels: specked() }, full_width: W as f64, undeclared: None, seed: [0, 0] }
}

/// The settings with one stroke on the speck, a click's two points.
fn stroked() -> PipelineSettings {
    let mut s = PipelineSettings::rest(oni_settings::ConversionMode::Positive, true);
    let id = Id::parse("0F2B6E4C-9A1D-4E7B-8C3A-5D6E7F809A1B").unwrap();
    s.corrections = vec![Correction { id, stroke: vec![Point { x: 0.5, y: 0.5 }, Point { x: 0.5 + 1e-4, y: 0.5 }], radius: 6.0, gesture: None }];
    s
}

/// The green at the speck's centre over the mean of a ring 12 to 16 pixels around it.
fn speck(pixels: &[f32], w: usize, h: usize) -> f32 {
    let at = |x: usize, y: usize| pixels[(y * w + x) * 4 + 1];
    let (cx, cy) = (w / 2, h / 2);
    let around = (cy - 16..=cy + 16).flat_map(|y| (cx - 16..=cx + 16).map(move |x| (x, y)));
    let ring: Vec<f32> = around.filter(|&(x, y)| (12..=16).contains(&x.abs_diff(cx).max(y.abs_diff(cy)))).map(|(x, y)| at(x, y)).collect();
    at(cx, cy) - ring.iter().sum::<f32>() / ring.len() as f32
}

fn engine(root: &Path) -> Option<crate::render::Shared> {
    let device = crate::render::Device::open().ok()?;
    let engine = Engine::shared(&device);
    engine.lock().unwrap().caches = Some(root.join("caches"));
    Some(engine)
}

#[test]
fn an_export_heals_strokes_whose_patch_was_never_made() {
    let root = std::env::temp_dir().join(format!("oni-export-heals-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let Some(engine) = engine(&root) else {
        eprintln!("no adapter: the export's heal is not exercised");
        return;
    };
    let (s, caches) = (stroked(), root.join("caches"));
    // Twin: the render laying only what is on disk keeps the speck, and makes no patch.
    let bare = render_full(&mut engine.lock().unwrap(), decoded(), &s).unwrap();
    let kept = speck(&bare.pixels, W, H);
    assert!(kept > 0.2, "the speck shows on the bare render: {kept}");
    assert!(!crate::patches::made(&caches, &s, &s.corrections[0]));
    let healed = |what: &str| {
        let out: Image = render_full_beside(&engine, decoded(), &s).unwrap();
        let left = speck(&out.pixels, W, H);
        assert!(left.abs() < kept / 20.0, "{what}: the speck stays in the file: {left} (bare {kept})");
        assert!(crate::patches::made(&caches, &s, &s.corrections[0]), "{what}: no patch made");
    };
    healed("never made");
    // A quit purges the patches: the next export makes them again.
    crate::patches::purge(&caches);
    healed("purged at a quit");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_contact_sheet_heals_strokes_whose_patch_was_never_made() {
    let root = std::env::temp_dir().join(format!("oni-sheet-heals-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let Some(engine) = engine(&root) else {
        eprintln!("no adapter: the contact sheet's heal is not exercised");
        return;
    };
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("F.tiff");
    let data: Vec<u16> = specked().iter().flat_map(|p| [p[0], p[1], p[2]].map(|v| (v * 65535.0).round() as u16)).collect();
    tiff::encoder::TiffEncoder::new(std::fs::File::create(&path).unwrap()).unwrap().write_image::<tiff::encoder::colortype::RGB16>(W as u32, H as u32, &data).unwrap();
    let target = Target { path, settings: stroked() };
    let negative = engine.prepare(full_decode(&target.path, crate::render::Reading::of(&target.settings)).unwrap()).unwrap();
    let tile = || {
        let mut e = engine.lock().unwrap();
        let sheet = e.render_laid(&[Laid::Frame(&negative, &target.settings)], W, &|_, _| (0, 0), (W as u32, H as u32)).unwrap();
        speck(&read_laid(&mut e, sheet).unwrap().pixels, W, H)
    };
    // Twin: the sheet as it was drawn, from what is on disk alone, keeps the speck.
    let kept = tile();
    assert!(kept > 0.2, "the speck shows on the bare tile: {kept}");
    heal_ahead(&engine, &target).unwrap();
    assert!(crate::patches::made(&root.join("caches"), &target.settings, &target.settings.corrections[0]), "no patch made");
    let left = tile();
    assert!(left.abs() < kept / 20.0, "the speck stays on the sheet: {left} (bare {kept})");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_retouched_jpeg_heals_again_on_its_new_reading_and_keeps_its_strokes() {
    let root = std::env::temp_dir().join(format!("oni-jpeg-heals-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let Some(engine) = engine(&root) else {
        eprintln!("no adapter: a retouched JPEG's heal is not exercised");
        return;
    };
    let rest = PipelineSettings::rest(oni_settings::ConversionMode::Digital, false).picking(oni_settings::VirtualStock::of("digital"));
    let s = PipelineSettings { corrections: stroked().corrections, ..rest };
    // Its patch was cut on the decode read on the file's own primaries; the new reading names another.
    let former = crate::render::Reading { primaries_converted: false, ..crate::render::Reading::of(&s) };
    let key = oni_pipeline::corrections::PatchKey::of(&s, &s.corrections[0]);
    assert!(key.reading == crate::render::Reading::of(&s).stamp() && key.reading != former.stamp(), "the former patch is read no more");
    let out: Image = render_full_beside(&engine, decoded(), &s).unwrap();
    let left = speck(&out.pixels, W, H);
    // Twin: the same render from what is on disk alone keeps the speck.
    let bare = speck(&render_full(&mut engine.lock().unwrap(), decoded(), &PipelineSettings { corrections: Vec::new(), ..s.clone() }).unwrap().pixels, W, H);
    assert!(bare > 0.2 && left.abs() < bare / 20.0, "the speck stays: {left} (bare {bare})");
    assert!(crate::patches::made(&root.join("caches"), &s, &s.corrections[0]) && s.corrections.len() == 1, "its stroke is kept and patched again");
    let _ = std::fs::remove_dir_all(&root);
}

/// A grained negative, a scratch along it, and its settings; `base` is the light of its bare film.
fn scratched(base: [f32; 3]) -> (Decoded, PipelineSettings) {
    let (w, h) = (900usize, 220usize);
    let hash = |x: usize, y: usize| {
        let mut v = (x as u32).wrapping_mul(73_856_093) ^ (y as u32).wrapping_mul(19_349_663);
        v ^= v >> 13;
        v = v.wrapping_mul(1_274_126_177);
        (v >> 8) as f32 / 16_777_216.0
    };
    let pixel = |i: usize| {
        let (x, y) = (i % w, i / w);
        let density = 1.4 + 0.2 * (hash(x, y) - 0.5);
        let d = y as f32 + 0.5 - 110.0;
        let left = (-density * (1.0 - 0.35 * (-d * d / 2.0).exp())).exp();
        [0.5 * left, 0.5 * left, 0.5 * left, 1.0]
    };
    let linear = Linear { width: w, height: h, pixels: (0..w * h).map(pixel).collect() };
    let path = (0..=15).map(|i| Point { x: f64::from(i) / 15.0, y: 0.5 }).collect();
    let mut s = PipelineSettings::rest(oni_settings::ConversionMode::Positive, true);
    s.scratches = vec![oni_settings::frame::Scratch::new(path, base)];
    (Decoded { linear, full_width: w as f64, undeclared: None, seed: [0, 0] }, s)
}

/// How far the scratch's three rows stand from the film 10 rows off them, at each end and between.
fn line(image: &Image) -> [f32; 3] {
    let mean = |row: usize, from: usize, to: usize| (from..to).map(|x| image.pixels[(row * image.width + x) * 4 + 1]).sum::<f32>() / (to - from) as f32;
    [(0, 60), (60, 840), (840, 900)].map(|(a, b)| ((109..112).map(|r| mean(r, a, b)).sum::<f32>() / 3.0 - (mean(99, a, b) + mean(121, a, b)) / 2.0).abs())
}

#[test]
fn an_export_repairs_a_scratch_whose_patches_were_never_made_and_fails_on_one_it_cannot() {
    let root = std::env::temp_dir().join(format!("oni-export-scratch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let Some(engine) = engine(&root) else {
        eprintln!("no adapter: the export's scratch is not exercised");
        return;
    };
    let caches = root.join("caches");
    let (decoded, s) = scratched([0.5; 3]);
    // Twin: the render laying only what is on disk keeps the scratch from end to end.
    let kept = line(&render_full(&mut engine.lock().unwrap(), decoded, &s).unwrap());
    assert!(kept.iter().all(|k| *k > 0.02) && crate::heal::awaits(&caches, &s), "{kept:?}");
    let repaired = |what: &str| {
        let left = line(&render_full_beside(&engine, scratched([0.5; 3]).0, &s).unwrap());
        assert!(left.iter().zip(&kept).all(|(l, k)| *l < k / 6.0), "{what}: {left:?} of {kept:?}");
        assert!(!crate::heal::awaits(&caches, &s), "{what}: a part without its patch");
    };
    repaired("never made");
    // A quit purges the patches: the next export makes them again.
    crate::patches::purge(&caches);
    repaired("purged at a quit");
    // A scratch that cannot be measured fails the file rather than stay in it.
    let (decoded, unmeasured) = scratched([0.01; 3]);
    assert!(matches!(render_full_beside(&engine, decoded, &unmeasured), Err(Failure::Scratch)), "told as a scratch, not as dust");
    let _ = std::fs::remove_dir_all(&root);
}

/// A grained negative with two scratches ten rows apart, the second repaired after the first.
fn tramlines() -> (Decoded, PipelineSettings) {
    let (w, h, rows) = (900usize, 220usize, [105.0f32, 115.0]);
    let hash = |x: usize, y: usize| {
        let mut v = (x as u32).wrapping_mul(73_856_093) ^ (y as u32).wrapping_mul(19_349_663);
        v ^= v >> 13;
        v = v.wrapping_mul(1_274_126_177);
        (v >> 8) as f32 / 16_777_216.0
    };
    let pixel = |i: usize| {
        let (x, y) = (i % w, i / w);
        let density = 1.4 + 0.2 * (hash(x, y) - 0.5);
        let lost: f32 = rows.iter().map(|r| 0.35 * (-(y as f32 + 0.5 - r).powi(2) / 2.0).exp()).sum();
        let left = (-density * (1.0 - lost)).exp();
        [0.5 * left, 0.5 * left, 0.5 * left, 1.0]
    };
    let linear = Linear { width: w, height: h, pixels: (0..w * h).map(pixel).collect() };
    let path = |row: f32| (0..=15).map(|i| Point { x: f64::from(i) / 15.0, y: f64::from(row) / h as f64 }).collect();
    let mut s = PipelineSettings::rest(oni_settings::ConversionMode::Positive, true);
    s.scratches = rows.iter().map(|r| oni_settings::frame::Scratch::new(path(*r), [0.5; 3])).collect();
    (Decoded { linear, full_width: w as f64, undeclared: None, seed: [0, 0] }, s)
}

#[test]
fn a_scratch_repaired_beside_another_leaves_the_others_repair_in_place() {
    let root = std::env::temp_dir().join(format!("oni-export-tramlines-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let Some(engine) = engine(&root) else {
        eprintln!("no adapter: two scratches side by side are not exercised");
        return;
    };
    // Each scratch's three rows against the film well off the pair.
    let lines = |image: &Image| {
        let mean = |row: usize| (60..840).map(|x| image.pixels[(row * image.width + x) * 4 + 1]).sum::<f32>() / 780.0;
        let ground = (mean(85) + mean(135)) / 2.0;
        [104usize, 114].map(|r| ((r..r + 3).map(mean).sum::<f32>() / 3.0 - ground).abs())
    };
    let (decoded, s) = tramlines();
    // Twin: the render laying only what is on disk keeps both.
    let kept = lines(&render_full(&mut engine.lock().unwrap(), decoded, &s).unwrap());
    assert!(kept.iter().all(|k| *k > 0.02), "{kept:?}");
    let left = lines(&render_full_beside(&engine, tramlines().0, &s).unwrap());
    println!("two scratches: {left:?} of {kept:?}");
    assert!(left[0] < kept[0] / 2.0 && left[1] < kept[1] / 4.0, "{left:?} of {kept:?}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_speck_healed_before_its_scratch_is_repaired_is_made_again_over_the_repair() {
    let root = std::env::temp_dir().join(format!("oni-export-speck-scratch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let Some(engine) = engine(&root) else {
        eprintln!("no adapter: a speck over a scratch is not exercised");
        return;
    };
    let (_, repaired) = scratched([0.5; 3]);
    let speck = Correction { id: Id::new(), stroke: vec![Point { x: 0.5, y: 0.5 }, Point { x: 0.5 + 1e-4, y: 0.5 }], radius: 8.0, gesture: None };
    let healed = PipelineSettings { scratches: Vec::new(), corrections: vec![speck.clone()], ..repaired.clone() };
    let both = PipelineSettings { corrections: vec![speck], ..repaired };
    // The scratch's rows within the speck's disk against the film ten rows off them.
    let at = |image: &Image| {
        let mean = |row: usize| (444..457).map(|x| image.pixels[(row * image.width + x) * 4 + 1]).sum::<f32>() / 13.0;
        ((109..112).map(mean).sum::<f32>() / 3.0 - (mean(99) + mean(121)) / 2.0).abs()
    };
    // Twin: healed before the repair, the speck's patch carries part of the scratch it was copied along (13 % of it here).
    let bare = at(&render_full(&mut engine.lock().unwrap(), scratched([0.5; 3]).0, &healed).unwrap());
    let before = at(&render_full_beside(&engine, scratched([0.5; 3]).0, &healed).unwrap());
    assert!(before > bare / 20.0, "{before} of {bare}");
    let after = at(&render_full_beside(&engine, scratched([0.5; 3]).0, &both).unwrap());
    println!("a speck over a scratch: {before} to {after}");
    assert!(after < before / 3.0, "{before} to {after}");
    let _ = std::fs::remove_dir_all(&root);
}
