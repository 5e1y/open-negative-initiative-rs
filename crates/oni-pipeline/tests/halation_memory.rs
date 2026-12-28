//! The memory a halation's glow is drawn in beside a whole frame, which an export holds and a phone counts.

mod common;

use common::graph;
use oni_graph::{Graph, Image, Source};
use oni_pipeline::{Pipeline, Request, halation};
use oni_settings::{ConversionMode, PipelineSettings, VirtualStock};

/// The long side of the plate a glow is drawn on, and a frame it is reduced off.
const PLATE: u32 = 2000;
const FRAME: u32 = 2400;

#[test]
fn a_glow_drawn_beside_a_whole_frame_takes_a_share_of_its_blurs_memory() {
    let mut s = PipelineSettings::rest(ConversionMode::Digital, false).on_stock(VirtualStock::NEUTRAL).per_pixel_only();
    (s.grain.amount, s.bloom.size, s.halation.amount, s.halation.size) = (0.0, 0.0, 1.0, 144.0);
    let past = |draw: &dyn Fn(&mut Graph, &Source)| {
        let mut g = graph("a_glow_drawn_beside_a_whole_frame")?;
        let frame = g.upload(FRAME, FRAME, &vec![[0.02, 0.02, 0.02, 1.0]; (FRAME * FRAME) as usize]).expect("a frame");
        let before = g.stats().live_bytes;
        draw(&mut g, &frame);
        Some(g.stats().peak_bytes - before)
    };
    let Some(laid) = past(&|g, frame| drop(Pipeline::new().scan(g, frame, &s, &Request::default(), &Default::default()).expect("a scan"))) else { return };
    // Twin: the plate's own blurs drawn at once.
    let at_once = past(&|g, frame| {
        let plate = Image::new(frame).lanczos(f64::from(PLATE) / f64::from(FRAME));
        g.materialise(&halation::glow(plate, &s)).expect("a glow");
    })
    .expect("a graph");
    // The plate and the glow stand whole at the end; what draws them does not.
    let plate = i64::from(PLATE * PLATE) * 16;
    assert!((laid - 2 * plate) * 2 < at_once - plate, "{laid} bytes for the glow, {at_once} drawn at once");
}
