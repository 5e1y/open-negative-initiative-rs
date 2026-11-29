//! Probe: each photo's brightest shares at rest (Lighting at rest, filters kept, no paper) in its measuring windows:
//! quantiles, and the gain a stop of Exposure lays on the odds. TSV on stdout.
use oni_app::render::{self, Reading};
use oni_measure::key::{Decoded, Measurer};
use oni_measure::lighting;
use oni_measure::plane::Plane;
use oni_measure::truncate::Stage;
use oni_measure::window::measurement_windows;
use oni_settings::PipelineSettings;
use oni_settings::tone::Print;
use std::path::Path;

fn main() {
    let m = Measurer::new(
        render::graph().expect("a GPU"),
        Box::new(|path: &Path, s: &PipelineSettings| {
            let d = render::decode_for(path, Reading::of(s), render::PREVIEW_SIDE)?;
            Ok(Decoded { width: d.linear.width as u32, height: d.linear.height as u32, pixels: d.linear.pixels, full_width: d.full_width })
        }),
        Box::new(|path: &Path, s: &PipelineSettings| format!("{path:?} {:?}", Reading::of(s))),
    );
    let qs = [0.9999f32, 0.995, 0.99, 0.95, 0.9, 0.75, 0.5, 0.25, 0.1];
    println!("photo\tmode\tstoredW\tstoredE\tper_stop\t{}", qs.map(|q| format!("q{q}")).join("\t"));
    for photo in std::env::args().skip(1) {
        let Ok(l) = oni_settings::sidecar::read(Path::new(&photo), oni_decode::decodes_via_mosaic(Path::new(&photo))) else { continue };
        let s = l.settings;
        if s.roll_reference.is_none() && s.mode != oni_settings::ConversionMode::Digital {
            continue;
        }
        let p = &s.print;
        let rest = PipelineSettings { print: Print { red: p.red, green: p.green, blue: p.blue, ..Print::default() }, print_paper: None, legacy_print: None, ..s.clone() };
        let Some(shares) = m.with(&photo, &rest, |r, copy| {
            let image = r.image(copy, &rest, Stage::ManualCurves)?;
            let e = image.extent();
            let plane = Plane::new(e.w as usize, e.h as usize, r.graph.render(&image, e, None).ok()?);
            let mut seen = measurement_windows(&plane.extent(), &rest);
            if seen.is_empty() {
                seen = vec![plane.extent()];
            }
            Some(seen.iter().flat_map(|w| { let (ww, hh, px) = plane.bitmap(w); lighting::brightest_shares(ww, hh, &px) }).collect::<Vec<f32>>())
        }) else { continue };
        let row: Vec<String> = qs.iter().map(|q| format!("{:.4}", lighting::quantile(shares.clone(), *q).unwrap_or(f32::NAN))).collect();
        println!("{}\t{:?}\t{:.3}\t{:.2}\t{:.4}\t{}", Path::new(&photo).file_name().unwrap().to_string_lossy(), s.mode, p.white_point, p.exposure, lighting::per_stop(&rest), row.join("\t"));
    }
}
