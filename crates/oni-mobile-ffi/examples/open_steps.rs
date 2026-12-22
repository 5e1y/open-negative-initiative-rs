//! `open_steps <folder> [frames]`: what a photo's opening and a tile cost the processor, step by step, on a roll of 24 MP
//! mosaics written in `folder`: LibRaw's read, the read back from the disk cache, the upload, a tile's reduction.

use oni_engine::render::{self, Device, Engine, Reading};
use std::path::{Path, PathBuf};
use std::time::Instant;

fn main() {
    let folder = PathBuf::from(std::env::args().nth(1).expect("a folder of its own"));
    let frames: usize = std::env::args().nth(2).and_then(|n| n.parse().ok()).unwrap_or(3);
    std::fs::create_dir_all(&folder).expect("a folder");
    let photos: Vec<PathBuf> = (0..frames).map(|i| folder.join(format!("frame{i}.dng"))).collect();
    photos.iter().filter(|p| !p.exists()).for_each(|p| oni_fixtures::dng::mosaic_dng_of(p, 6048, 4032));
    let caches = folder.join("caches");
    let _ = std::fs::remove_dir_all(&caches);
    oni_decode::cache::keep_in(caches, 4 << 30);
    let device = Device::open().expect("a GPU");
    let engine = Engine::shared(&device);
    let reading = Reading::default;
    let timed = |name: &str, run: &mut dyn FnMut(&Path)| {
        let mut each: Vec<f64> = photos.iter().map(|p| { let at = Instant::now(); run(p); at.elapsed().as_secs_f64() * 1e3 }).collect();
        each.sort_by(f64::total_cmp);
        println!("{name:<44} {:>7.1} ms p50, {:>7.1} worst", each[each.len() / 2], each[each.len() - 1]);
    };
    timed("a tile's decode, nothing kept", &mut |p| drop(render::decode_for(p, reading(), render::PREVIEW_SIDE).expect("a decode")));
    timed("kept ahead: LibRaw and the disk", &mut |p| render::keep(p, &reading()));
    timed("read back and turned into floats", &mut |p| drop(render::decode(p, reading()).expect("a decode")));
    let decoded: Vec<_> = photos.iter().map(|p| render::decode(p, reading()).expect("a decode")).collect();
    let mut at = decoded.iter();
    timed("a tile's reduction", &mut |_| drop(render::shrunk(&at.next().expect("one each").linear, 960.0)));
    let mut at = decoded.into_iter();
    timed("laid on the GPU and reduced", &mut |_| drop(engine.prepare(at.next().expect("one each")).expect("a negative")));
}
