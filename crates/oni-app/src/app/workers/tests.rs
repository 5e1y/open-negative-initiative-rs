//! The thumbnails' own engine: a thumbnail drawn on it leaves the editor's engine free, and draws the pixels the
//! editor's engine draws, its proof laid.

use super::*;
use crate::render::{Decoded, Device, Engine, Linear};
use std::sync::atomic::AtomicBool;

/// A half-size RAW's decode, 6 MP of saturated hues the sRGB proof clips.
fn decoded() -> Decoded {
    let (w, h) = (3000usize, 2000usize);
    let pixels = (0..w * h).map(|i| [0.05 + (i % w) as f32 / w as f32 * 0.9, 0.9 - (i / w) as f32 / h as f32 * 0.85, 0.08, 1.0]).collect();
    Decoded { linear: Linear { width: w, height: h, pixels }, full_width: w as f64, undeclared: None, seed: [0, 0] }
}

/// A thumbnail as the painter draws one: the decode laid and reduced, then rendered at the tile's side.
fn thumbnail(engine: &Shared, settings: &oni_settings::PipelineSettings) -> Linear {
    let negative = engine.prepare(decoded()).unwrap();
    engine.lock().unwrap().render(&negative, &settings.per_pixel_only(), Some(thumbnails::SIDE)).unwrap()
}

/// The longest wait for the editor's engine, taken every millisecond while `painting` draws thumbnails on another thread.
fn longest_wait(editor: &Shared, painting: Shared) -> (Duration, usize) {
    let done = Arc::new(AtomicBool::new(false));
    let flag = done.clone();
    let settings = crate::render::prewarm::busy();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(());
        for _ in 0..4 {
            thumbnail(&painting, &settings);
        }
        flag.store(true, Ordering::Release);
    });
    rx.recv().unwrap();
    let mut waits = Vec::new();
    while !done.load(Ordering::Acquire) {
        let asked = Instant::now();
        drop(editor.lock().unwrap());
        waits.push(asked.elapsed());
        std::thread::sleep(Duration::from_millis(1));
    }
    (waits.iter().max().copied().unwrap_or_default(), waits.len())
}

/// Thumbnails drawn on the painter's own engine never hold the editor's: its lock comes at once throughout. The twin,
/// the painter drawing on the editor's engine as a shared one would, makes the lock wait a thumbnail's render.
#[test]
fn a_thumbnail_drawn_on_the_painters_engine_leaves_the_editors_free() {
    let Ok(device) = Device::open() else {
        eprintln!("no adapter: the painter's engine is not exercised");
        return;
    };
    let editor = Engine::shared(&device);
    // Every kernel a thumbnail reaches compiled once, so neither run waits on Metal's compiler.
    thumbnail(&editor, &crate::render::prewarm::busy());
    let (apart, locks) = longest_wait(&editor, own_engine(&editor));
    let (shared, twin_locks) = longest_wait(&editor, editor.clone());
    println!("editor's lock: {apart:?} at worst over {locks} beside the painter's engine; twin {shared:?} over {twin_locks} on its own");
    assert!(locks >= 20 && twin_locks >= 20, "the thumbnails were too short to judge");
    assert!(apart < Duration::from_millis(5), "the editor's engine waited {apart:?} while thumbnails were drawn apart");
    assert!(shared > apart * 4 && shared > Duration::from_millis(5), "twin: the shared engine's wait went unseen: {shared:?}");
}

/// The painter's engine lays the editor's proof, so a thumbnail's pixels are the editor's to the bit; the twin, an engine
/// apart without the proof, leaves the hues the sRGB proof clips unclipped.
#[test]
fn a_thumbnail_on_the_painters_engine_draws_the_editors_pixels() {
    let Ok(device) = Device::open() else {
        eprintln!("no adapter: the painter's engine is not exercised");
        return;
    };
    let editor = Engine::shared(&device);
    editor.lock().unwrap().proof.wanted = Some(crate::proof::wanted(oni_colour::Space::Srgb, false));
    let settings = crate::render::prewarm::busy();
    let on_editor = thumbnail(&editor, &settings);
    let on_own = thumbnail(&own_engine(&editor), &settings);
    assert_eq!((on_own.width, on_own.height), (on_editor.width, on_editor.height));
    assert!(on_own.pixels == on_editor.pixels, "a thumbnail on the painter's engine moved from the editor's");
    let unproofed = thumbnail(&editor.apart().unwrap(), &settings);
    let moved = unproofed.pixels.iter().zip(&on_editor.pixels).map(|(a, b)| (0..3).map(|c| (a[c] - b[c]).abs()).fold(0.0f32, f32::max)).fold(0.0f32, f32::max);
    println!("a thumbnail apart without the proof moves by {moved} at most");
    assert!(moved > 1e-3, "twin: the proof's clip went unseen ({moved})");
}

/// An idle painter's engine, trimmed, keeps its pipeline's tables alone (its curves, tens of KB), no texture of a photo;
/// the twin, as its last thumbnail left it, still holds that thumbnail's textures, 11 MB.
#[test]
fn an_idle_painters_engine_once_trimmed_holds_no_texture_of_a_photo() {
    let Ok(device) = Device::open() else {
        eprintln!("no adapter: the painter's engine is not exercised");
        return;
    };
    let painter = own_engine(&Engine::shared(&device));
    thumbnail(&painter, &crate::render::prewarm::busy());
    let held = painter.lock().unwrap().stats().live_bytes;
    painter.lock().unwrap().trim();
    let left = painter.lock().unwrap().stats().live_bytes;
    println!("the painter's engine: {} KB after a thumbnail, {} KB once trimmed", held >> 10, left >> 10);
    assert!(held > 1 << 20, "twin: the textures a thumbnail leaves went unseen ({held} bytes)");
    assert!(left < 256 << 10, "an idle painter's engine still holds {left} bytes");
}
