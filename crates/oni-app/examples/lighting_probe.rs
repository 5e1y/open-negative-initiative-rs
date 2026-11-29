//! Probe: Auto Lighting on photos, the press timed on a copy made ahead, its landing checked by a render, and renders.
use oni_app::render::{self, Device, Engine, Linear, Reading};
use oni_measure::key::{Decoded, Measurer};
use oni_measure::lighting;
use oni_settings::PipelineSettings;
use oni_settings::tone::Print;
use std::io::Write;
use std::path::Path;
use std::time::Instant;

fn write(out: &Path, name: &str, l: &Linear) {
    let mut f = std::io::BufWriter::new(std::fs::File::create(out.join(format!("{name}.f32"))).unwrap());
    writeln!(f, "{} {}", l.width, l.height).unwrap();
    for p in &l.pixels {
        for v in &p[..3] {
            f.write_all(&v.to_le_bytes()).unwrap();
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = Path::new(&args[0]);
    let shoot: Vec<&str> = args[1].split(',').collect();
    std::fs::create_dir_all(out).unwrap();
    let m = Measurer::new(
        render::graph().expect("a GPU"),
        Box::new(|path: &Path, s: &PipelineSettings| {
            let d = render::decode_for(path, Reading::of(s), render::PREVIEW_SIDE)?;
            Ok(Decoded { width: d.linear.width as u32, height: d.linear.height as u32, pixels: d.linear.pixels, full_width: d.full_width })
        }),
        Box::new(|path: &Path, s: &PipelineSettings| format!("{path:?} {:?}", Reading::of(s))),
    );
    let device = Device::open().expect("a GPU");
    let engine = Engine::shared(&device);
    let mut presses = Vec::new();
    for photo in &args[2..] {
        let path = Path::new(photo);
        let name = path.file_stem().unwrap().to_string_lossy().replace(".NEF", "");
        let Ok(l) = oni_settings::sidecar::read(path, true) else { continue };
        let s = l.settings;
        let t = Instant::now();
        m.prepare(photo, &s);
        let decode = t.elapsed();
        let t = Instant::now();
        let Some((w, e)) = m.with(photo, &s, |r, copy| lighting::auto(r, copy, &s)) else { continue };
        let press = t.elapsed();
        presses.push(press.as_secs_f64() * 1e3);
        let p = &s.print;
        let mut lit = PipelineSettings { print: Print { red: p.red, green: p.green, blue: p.blue, ..Print::default() }, print_paper: None, legacy_print: None, ..s.clone() };
        (lit.print.white_point, lit.print.exposure) = (w, e);
        let h = m.with(photo, &lit, |r, copy| lighting::highlights(r, copy, &lit)).unwrap_or(f32::NAN);
        println!("{name}: stored W {:+.3} E {:+.2} | auto W {w:+.3} E {e:+.2}, highlights printed {h:.3} | decode {:.0} ms, press {:.1} ms", p.white_point, p.exposure, decode.as_secs_f64() * 1e3, press.as_secs_f64() * 1e3);
        if shoot.contains(&name.as_str()) {
            let mut eng = engine.lock().unwrap();
            let negative = eng.prepare(render::decode(path, Reading::of(&s)).unwrap()).unwrap();
            let stored = PipelineSettings { print_paper: None, legacy_print: None, ..s.clone() };
            write(out, &format!("{name}-before"), &eng.render(&negative, &stored, Some(1200)).unwrap());
            write(out, &format!("{name}-after"), &eng.render(&negative, &PipelineSettings { print: Print { white_point: w, exposure: e, ..s.print }, ..stored.clone() }, Some(1200)).unwrap());
        }
    }
    presses.sort_by(f64::total_cmp);
    if !presses.is_empty() {
        println!("presses: {} photos, median {:.1} ms, worst {:.1} ms", presses.len(), presses[presses.len() / 2], presses[presses.len() - 1]);
    }
}
