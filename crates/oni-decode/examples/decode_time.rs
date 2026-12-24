//! `decode_time <raw> [times]`: what reading a RAW at half size costs, decoded, kept and read back.

use oni_decode::{HALF, Neutral, cache, decode_with, keep};
use std::time::Instant;

fn main() {
    let mut args = std::env::args().skip(1);
    let raw = std::path::PathBuf::from(args.next().expect("a RAW"));
    let times: usize = args.next().and_then(|n| n.parse().ok()).unwrap_or(5);
    let dir = std::env::temp_dir().join(format!("oni-decode-time-{}", std::process::id()));
    let timed = |name: &str, run: &mut dyn FnMut()| {
        let mut took: Vec<f64> = (0..times).map(|_| { let at = Instant::now(); run(); at.elapsed().as_secs_f64() * 1e3 }).collect();
        took.sort_by(f64::total_cmp);
        println!("{name:<34} {:>7.1} ms, best {:>7.1}", took[times / 2], took[0]);
    };
    let read = || decode_with(&raw, 1.0, HALF, Neutral::Negative, false, &|| {}).expect("a decode");
    timed("decoded, nothing kept", &mut || drop(read()));
    cache::keep_in(dir.clone(), u64::MAX);
    timed("decoded and kept", &mut || { let _ = std::fs::remove_dir_all(&dir); drop(read()) });
    timed("kept alone", &mut || { let _ = std::fs::remove_dir_all(&dir); keep(&raw, 1.0, HALF, Neutral::Negative).expect("kept") });
    timed("read back", &mut || drop(read()));
    let _ = std::fs::remove_dir_all(&dir);
}
