//! The measurer keeps a frame's measuring copy, so a second press reads without decoding again.

use oni_measure::key::{Decoded, Measurer};
use oni_settings::PipelineSettings;
use oni_settings::cg::Point;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

fn measurer(decodes: Arc<AtomicUsize>) -> Option<Measurer> {
    let graph = oni_graph::Graph::new().ok()?;
    Some(Measurer::new(
        graph,
        Box::new(move |_, _| {
            decodes.fetch_add(1, Ordering::SeqCst);
            let (width, height) = (300u32, 200u32);
            let pixels = (0..width * height).map(|i| [0.2 + (i % 7) as f32 * 0.05, 0.3, 0.4, 1.0]).collect();
            Ok(Decoded { width, height, pixels, full_width: f64::from(width) })
        }),
        Box::new(|_: &std::path::Path, s: &PipelineSettings| format!("{}", s.primaries_converted)),
    ))
}

#[test]
fn a_frame_read_twice_the_same_way_is_decoded_once() {
    let decodes = Arc::new(AtomicUsize::new(0));
    let Some(m) = measurer(decodes.clone()) else { return };
    let s = PipelineSettings::default();
    m.prepare("a", &s);
    let read = m.with("a", &s, |_, copy| Some(copy.source.extent()));
    assert!(read.is_some());
    assert_eq!(decodes.load(Ordering::SeqCst), 1, "the prepared copy is read");
    // Twin: another reading, then a third frame pushing both out, each decode again.
    let other = PipelineSettings { primaries_converted: !s.primaries_converted, ..s.clone() };
    m.with("a", &other, |_, _| Some(()));
    assert_eq!(decodes.load(Ordering::SeqCst), 2, "another reading decodes again");
    m.with("b", &s, |_, _| Some(()));
    m.with("a", &s, |_, _| Some(()));
    assert_eq!(decodes.load(Ordering::SeqCst), 4, "two copies kept, the oldest let go");
}

#[test]
fn a_reading_that_panics_leaves_the_next_one_to_read() {
    let decodes = Arc::new(AtomicUsize::new(0));
    let Some(m) = measurer(decodes.clone()) else { return };
    let s = PipelineSettings::default();
    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| m.with("a", &s, |_, _| -> Option<()> { panic!("a reading fails") })));
    assert!(panicked.is_err());
    assert!(m.with("a", &s, |_, copy| Some(copy.source.extent())).is_some(), "a panic left the measurer reading nothing");
    // Twin: the copy made before the panic is dropped with it, so the frame is decoded again.
    assert_eq!(decodes.load(Ordering::SeqCst), 2);
}

/// The frame a pick reads is rendered once: a reading beside the first needs neither the decode nor the engine another
/// reading holds, and gives what a frame rendered for it alone gives.
#[test]
fn a_base_is_read_beside_the_first_while_another_reading_holds_the_engine() {
    let decodes = Arc::new(AtomicUsize::new(0));
    let Some(m) = measurer(decodes.clone()) else { return };
    let s = PipelineSettings::default();
    let (one, beside) = (Point::new(0.5, 0.5), Point::new(0.52, 0.5));
    m.prepare_base("a", &s);
    let held = m.bare(|_| std::thread::scope(|scope| scope.spawn(|| m.base("a", &s, beside, 1.0)).join().ok()?)).expect("read while the engine is held");
    assert_eq!(decodes.load(Ordering::SeqCst), 1);
    let fresh = measurer(decodes.clone()).expect("a device");
    assert_eq!(Some(held), fresh.base("a", &s, beside, 1.0));
    // Twins: a disc elsewhere reads otherwise, and another photo is never read on the one kept.
    assert_ne!(Some(held), m.base("a", &s, one, 1.0));
    m.base("b", &s, one, 1.0);
    assert_eq!(decodes.load(Ordering::SeqCst), 3);
}

#[test]
fn memory_given_back_leaves_no_copy_kept() {
    let decodes = Arc::new(AtomicUsize::new(0));
    let Some(m) = measurer(decodes.clone()) else { return };
    let s = PipelineSettings::default();
    m.prepare("a", &s);
    // Twin: the copy lies on the GPU until it is asked back.
    assert!(m.stats().live_bytes > 0);
    m.trim();
    assert_eq!(m.stats().live_bytes, 0);
    assert!(m.with("a", &s, |_, copy| Some(copy.source.extent())).is_some());
    assert_eq!(decodes.load(Ordering::SeqCst), 2, "made again at its next reading");
}
