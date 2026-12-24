//! `film_effects <photo> <out> < jobs`: a digital photo's film effects on the export's chain, a job a line as its words say:
//! `name film side x y w h [key=value ...]`, side 0 for whole, the rectangle in shares; each `w h` then f32 RGB, Rec. 2020.

use oni_engine::render::{self, Device, Engine, Reading};
use oni_graph::Rect;
use oni_pipeline::Request;
use oni_settings::{ConversionMode, PaperStock, PipelineSettings, VirtualStock};
use std::io::{BufRead, Write};
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (photo, out) = (Path::new(&args[0]), Path::new(&args[1]));
    std::fs::create_dir_all(out).unwrap();
    let mosaic = !photo.extension().is_some_and(|e| ["tif", "tiff", "jpg", "jpeg"].iter().any(|k| e.eq_ignore_ascii_case(k)));
    let rest = PipelineSettings::rest(ConversionMode::Digital, mosaic);
    let device = Device::open().expect("a GPU");
    let engine = Engine::shared(&device);
    let mut e = engine.lock().unwrap();
    let full = e.full(render::decode_full(photo, Reading::of(&rest)).expect("a decode")).unwrap();
    let r = full.extent();
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let w: Vec<&str> = line.split_whitespace().collect();
        if w.is_empty() {
            continue;
        }
        let stock = VirtualStock::of(Box::leak(w[1].to_string().into_boxed_str()));
        assert!(stock.is_known(), "no stock file defines {}", w[1]);
        let mut s = rest.picking(stock);
        for pair in &w[7..] {
            let (k, v) = pair.split_once('=').unwrap();
            let n = || v.parse::<f32>().unwrap();
            match k {
                "grain" => s.grain.amount = n(),
                "grain-size" => s.grain.size = n(),
                "halation" => s.halation.amount = n(),
                "halation-size" => s.halation.size = n(),
                "bloom" => s.bloom.size = n(),
                "paper" => s.print_paper = (v != "none").then(|| PaperStock::of(Box::leak(v.to_string().into_boxed_str()))),
                _ => panic!("{k}"),
            }
        }
        let side: f64 = w[2].parse().unwrap();
        let long = f64::from(r.w.max(r.h));
        let request = Request { scale: if side > 0.0 { (side / long).min(1.0) } else { 1.0 }, ..Request::default() };
        let image = e.unproofed(&full, [7, 11], &s, &request).unwrap();
        let x = image.extent();
        let f: Vec<f64> = w[3..7].iter().map(|v| v.parse().unwrap()).collect();
        let at = |share: f64, of: u32| (share * f64::from(of)).round();
        let rect = Rect::new(x.x + at(f[0], x.w) as i32, x.y + at(f[1], x.h) as i32, at(f[2], x.w) as u32, at(f[3], x.h) as u32);
        let (graph, _) = e.parts();
        let pixels = graph.render(&image, rect, None).unwrap();
        let mut file = std::io::BufWriter::new(std::fs::File::create(out.join(format!("{}.f32", w[0]))).unwrap());
        writeln!(file, "{} {}", rect.w, rect.h).unwrap();
        for p in &pixels {
            for v in &p[..3] {
                file.write_all(&v.to_le_bytes()).unwrap();
            }
        }
        println!("{} {}x{}", w[0], rect.w, rect.h);
    }
}
