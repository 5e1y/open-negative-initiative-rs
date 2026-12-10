//! `welcome_stage <out.png> <gift|message> [seconds since opened] [width height]`: the stage as the GPU draws it;
//! `--takes <dir>`: each gift's still and its take's frames. `ONI_STAGE_WGSL`: a shader's folder; `ONI_STAGE_TIME`: a pace.

mod stage;

use oni_engine::render::Device;
use oni_engine::stage::direction::{Cue, TAKE_RATE, TAKE_SHAPE, frame, frames};
use stage::{FINISH, Stage, source};
use std::path::Path;
use std::time::Instant;

/// A take's height in pixels: as fine as a large window shows its gift.
const TALL: u32 = 1000;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let gpu = Device::open().expect("a GPU");
    let (shader, finish) = match std::env::var("ONI_STAGE_WGSL") {
        Ok(folder) => {
            let read = |part: &str| std::fs::read_to_string(format!("{folder}/{part}.wgsl")).unwrap();
            (["scene", "light", "picture"].map(read).join("\n"), read("finish"))
        }
        Err(_) => (source(), FINISH.to_string()),
    };
    let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let mut stage = Stage::with_source(&gpu.device, &shader, &finish);
    if let Some(error) = pollster::block_on(scope.pop()) {
        panic!("{error}");
    }
    if args[0] == "--takes" {
        let out = Path::new(&args[1]);
        let size = ((TALL as f32 * TAKE_SHAPE).round() as u32, TALL);
        for gift in 0..4 {
            let folder = out.join(format!("gift-{gift}"));
            std::fs::create_dir_all(&folder).unwrap();
            jpeg(&out.join(format!("gift-{gift}-closed.jpg")), &drawn(&gpu, &mut stage, &Cue::at(Some(gift), None), size), size);
            // From its opening to its first black frame, the sheet's own ground once the take has run.
            for k in 0..frames(gift) {
                let pixels = drawn(&gpu, &mut stage, &Cue::at(Some(gift), Some(k as f32 / TAKE_RATE)), size);
                png(&folder.join(format!("{k:04}.png")), &pixels, size);
            }
            println!("{}", folder.display());
        }
        return;
    }
    let number = |i: usize, rest: f32| args.get(i).map_or(rest, |v| v.parse().unwrap());
    let gift = args[1].parse::<usize>().ok();
    let since = args.get(2).map(|v| v.parse::<f32>().unwrap()).filter(|s| *s >= 0.0);
    let (width, height) = (number(3, 1728.0) as u32, number(4, 1080.0) as u32);
    let mut cue = Cue::at(gift, since);
    cue.aspect = width as f32 / height as f32;
    if let Some(count) = std::env::var("ONI_STAGE_TIME").ok().and_then(|v| v.parse::<u32>().ok()) {
        let target = Stage::target(&gpu.device, width, height);
        let began = Instant::now();
        for _ in 0..count {
            cue.clock += 0.008;
            stage.draw(&gpu.device, &gpu.queue, &frame(&cue), &target);
            gpu.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        }
        println!("{:.2} ms a picture", began.elapsed().as_secs_f64() * 1000.0 / f64::from(count));
    }
    png(Path::new(&args[0]), &drawn(&gpu, &mut stage, &cue, (width, height)), (width, height));
}

fn png(path: &Path, rgba: &[u8], (width, height): (u32, u32)) {
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).unwrap()), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().unwrap().write_image_data(rgba).unwrap();
}

fn drawn(gpu: &Device, stage: &mut Stage, cue: &Cue, (width, height): (u32, u32)) -> Vec<u8> {
    let target = Stage::target(&gpu.device, width, height);
    stage.draw(&gpu.device, &gpu.queue, &frame(cue), &target);
    oni_engine::display::read_back(&gpu.device, &gpu.queue, &target, width, height).expect("the picture")
}

fn jpeg(path: &Path, rgba: &[u8], (width, height): (u32, u32)) {
    let encoder = jpeg_encoder::Encoder::new_file(path, 92).unwrap();
    encoder.encode(rgba, width as u16, height as u16, jpeg_encoder::ColorType::Rgba).unwrap();
    println!("{}", path.display());
}
