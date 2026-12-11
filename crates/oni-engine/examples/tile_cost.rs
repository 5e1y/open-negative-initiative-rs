//! `tile_cost <photo>…`: each photo's gallery tile timed as the tile thread draws it, from its preview's decode and from
//! that decode first averaged down on the CPU to a few sides, and how far each tile lies from the preview's, in 8-bit
//! sRGB levels.

use oni_engine::render::{self, Device, Engine, Linear, Reading};
use oni_settings::sidecar;
use std::path::Path;
use std::time::Instant;

fn srgb(v: f32) -> f64 {
    let v = f64::from(v.clamp(0.0, 1.0));
    255.0 * if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

fn main() {
    let photos: Vec<String> = std::env::args().skip(1).collect();
    let device = Device::open().expect("a GPU");
    let engine = Engine::shared(&device);
    engine.prewarm();
    for photo in &photos {
        let photo = Path::new(photo);
        let s = sidecar::read(photo, true).expect("a sidecar").settings.per_pixel_only();
        let decoded = render::decode_for(photo, Reading::of(&s), render::PREVIEW_SIDE).expect("a decode");
        let mut base: Option<Linear> = None;
        let mut line = String::new();
        for side in [None, Some(1280.0), Some(960.0), Some(640.0)] {
            let started = Instant::now();
            let linear = side.map_or_else(|| decoded.linear.clone(), |side| render::shrunk(&decoded.linear, side));
            let d = render::Decoded { linear, full_width: decoded.full_width, undeclared: decoded.undeclared, seed: decoded.seed };
            let shrink = started.elapsed().as_secs_f64() * 1e3;
            let started = Instant::now();
            let negative = engine.prepare(d).expect("prepared");
            let prepare = started.elapsed().as_secs_f64() * 1e3;
            let started = Instant::now();
            let tile = engine.lock().unwrap().render(&negative, &s, Some(oni_engine::thumbnails::SIDE)).expect("a tile");
            let render = started.elapsed().as_secs_f64() * 1e3;
            let off = match &base {
                Some(b) if b.width == tile.width && b.height == tile.height => {
                    let mut d: Vec<f64> = b.pixels.iter().zip(&tile.pixels).flat_map(|(p, q)| (0..3).map(move |c| (srgb(p[c]) - srgb(q[c])).abs())).collect();
                    d.sort_by(f64::total_cmp);
                    format!("mean {:.2} p99 {:.1} max {:.1}", d.iter().sum::<f64>() / d.len() as f64, d[d.len() * 99 / 100], d[d.len() - 1])
                }
                Some(b) => format!("size {}x{} against {}x{}", tile.width, tile.height, b.width, b.height),
                None => String::new(),
            };
            line += &format!("\n  {:>5}: shrink {shrink:5.1} + prepare {prepare:5.1} + render {render:5.1} ms {off}", side.map_or("2000".into(), |s| format!("{s}")));
            base.get_or_insert(tile);
        }
        println!("{}{line}", photo.file_name().unwrap().to_string_lossy());
    }
}
