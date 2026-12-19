//! Each lone frame's channels read in blocks at its own gains, before the levels, as its roll's measure reads them:
//! per channel its black, its white and the shares at 10 % and 90 % of its counts, one line a frame; each cell's
//! three medians written to `<out>/<name>.cells`, one cell a line.

use oni_measure::truncate::Stage;
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (folders, support) = (Path::new(&args[1]), Path::new(&args[2]));
    let _core = oni_mobile_ffi::Core::new(support.join("support").to_string_lossy().into(), support.join("caches").to_string_lossy().into(), "en".into()).unwrap();
    let mut names: Vec<_> = std::fs::read_dir(folders).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    for n in names {
        let raw = folders.join(&n).join(format!("{n}.RW2"));
        let path = raw.to_string_lossy().into_owned();
        let s = oni_settings::sidecar::read(&raw, true).unwrap().settings;
        let r = s.roll_reference.clone().unwrap();
        let read = oni_engine::measuring::measurer().unwrap().with(&path, &s, |rd, copy| Some(rd.reading(copy, &s, Stage::Levels))).unwrap();
        let cells: String = read.cells.iter().map(|c| format!("{} {} {}\n", c[0], c[1], c[2])).collect();
        std::fs::write(support.join(format!("{n}.cells")), cells).unwrap();
        let h = read.histogram;
        let last = (h.rgb.len() - 1) as f32;
        let at = |c: usize, p: f32| {
            let total: f32 = h.rgb.iter().map(|b| b[c]).sum();
            let mut run = 0.0;
            for (i, b) in h.rgb.iter().enumerate() {
                run += b[c];
                if run >= p * total {
                    return i as f32 / last;
                }
            }
            1.0
        };
        let row: Vec<String> = (0..3).map(|c| format!("{:.5} {:.5} {:.5} {:.5}", r.black[c], r.white[c], at(c, 0.10), at(c, 0.90))).collect();
        println!("{n} {}", row.join(" "));
    }
}
