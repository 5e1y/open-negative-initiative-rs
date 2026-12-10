//! `auto_balance_board <out> <neutrals> <photo>...`: each photo balanced by the app's own key, rendered as its sidecar
//! holds it with no balance, each Auto White Balance choice, its own filters, and the filters that grey its real neutrals
//! (`name x0 y0 x1 y1 ...`, fractions of the rendered frame, rows top first); each render written as `w h` then f32 RGB,
//! linear Rec. 2020. `ONI_SUPPORT` names the support folder whose flat-field masks the app lays.

use oni_engine::render::{self, Device, Engine, Linear, Reading};
use oni_core::balance::{self, Measure};
use oni_measure::filter_balance::{self, filtered, filters_to_axes, printable};
use oni_measure::key::{Decoded, Measurer};
use oni_settings::PipelineSettings;
use std::io::Write;
use std::path::Path;

fn write(out: &Path, name: &str, l: &Linear) {
    let mut f = std::io::BufWriter::new(std::fs::File::create(out.join(format!("{name}.f32"))).unwrap());
    writeln!(f, "{} {}", l.width, l.height).unwrap();
    for p in &l.pixels {
        for v in &p[..3] {
            f.write_all(&v.to_le_bytes()).unwrap();
        }
    }
}

/// The mean of the boxes' printable pixels.
fn boxed(l: &Linear, rects: &[[f32; 4]]) -> Option<[f32; 3]> {
    let (w, h) = (l.width as f32, l.height as f32);
    let (mut sum, mut n) = ([0.0f64; 3], 0usize);
    for r in rects {
        for y in (r[1] * h) as usize..(r[3] * h) as usize {
            for x in (r[0] * w) as usize..(r[2] * w) as usize {
                let p = l.pixels[y * l.width + x];
                if printable([p[0], p[1], p[2]]) && p[0].min(p[1]).min(p[2]) > 0.0 {
                    (0..3).for_each(|c| sum[c] += f64::from(p[c]));
                    n += 1;
                }
            }
        }
    }
    (n > 0).then(|| sum.map(|v| (v / n as f64) as f32))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = Path::new(&args[0]);
    let neutrals = std::fs::read_to_string(&args[1]).unwrap_or_default();
    std::fs::create_dir_all(out).unwrap();
    let support = std::env::var_os("ONI_SUPPORT").map(std::path::PathBuf::from);
    let plain;
    let m: &Measurer = match &support {
        Some(at) => {
            oni_engine::measuring::set_folders(at, None);
            oni_engine::measuring::measurer().expect("a GPU")
        }
        None => {
            plain = Measurer::new(
                render::graph().expect("a GPU"),
                Box::new(|path: &Path, s: &PipelineSettings| {
                    let d = render::decode_for(path, Reading::of(s), render::PREVIEW_SIDE)?;
                    Ok(Decoded { width: d.linear.width as u32, height: d.linear.height as u32, pixels: d.linear.pixels, full_width: d.full_width })
                }),
                Box::new(|path: &Path, s: &PipelineSettings| format!("{path:?} {:?}", Reading::of(s))),
            );
            &plain
        }
    };
    let device = Device::open().expect("a GPU");
    let engine = Engine::shared(&device);
    engine.lock().unwrap().support = support.clone();
    let mut summary = Vec::new();
    for photo in &args[2..] {
        let path = Path::new(photo);
        let name = path.file_stem().unwrap().to_string_lossy().replace(".RW2", "");
        let s = oni_settings::sidecar::read(path, true).expect("a sidecar").settings;
        let started = std::time::Instant::now();
        let Some(outcome) = m.balance(photo, &s) else { continue };
        let took = started.elapsed();
        let mut e = engine.lock().unwrap();
        let Ok(decoded) = render::decode(path, Reading::of(&s)) else { continue };
        let negative = e.prepare(decoded).unwrap();
        let pure = |f: [f32; 3]| {
            let mut t = s.clone();
            filtered(&mut t, f);
            t
        };
        let rects: Vec<[f32; 4]> = neutrals
            .lines()
            .find(|l| l.starts_with(&format!("{name} ")))
            .map(|l| l.split_whitespace().skip(1).map(|v| v.parse().unwrap()).collect::<Vec<f32>>().chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect())
            .unwrap_or_default();
        let grey = filter_balance::filters(false, |f| boxed(&e.render(&negative, &pure(f), Some(600)).ok()?, &rects)).unwrap_or([0.0; 3]);
        let [_, neutral, natural, warm, cold] = balance::Auto::ALL.map(|a| balance::pressed(&outcome, &s, a).print.filters());
        let variants = [("none", [0.0; 3]), ("neutral", neutral), ("natural", natural), ("warm", warm), ("cold", cold), ("own", s.print.filters()), ("grey", grey)];
        println!("{name}: the key in {took:?}");
        for (label, f) in &variants {
            let (t, n) = filters_to_axes(*f);
            println!("  {label:<5} T {t:+.3} N {n:+.3}");
            write(out, &format!("{name}-{label}"), &e.render(&negative, &pure(*f), Some(1200)).unwrap());
        }
        let row: Vec<String> = variants.iter().map(|(l, f)| format!("\"{l}\": [{}, {}, {}]", f[0], f[1], f[2])).collect();
        summary.push(format!("\"{name}\": {{{}, \"key_ms\": {}}}", row.join(", "), took.as_secs_f64() * 1e3));
    }
    std::fs::write(out.join("summary.json"), format!("{{{}}}", summary.join(",\n"))).unwrap();
}
