//! A decode called off from another thread stops at LibRaw's next step, its error saying so.

use std::path::PathBuf;
use std::time::{Duration, Instant};

fn raw() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("ONI_RAW_DIR")?);
    std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("nef")))
}

/// A whole decode on its own thread, called off `after` that long when given: its outcome and how long it ran.
fn run(raw: PathBuf, after: Option<Duration>) -> (Result<(), oni_decode::DecodeError>, Duration) {
    let flag = oni_decode::Abandon::default();
    let watched = flag.clone();
    let decode = std::thread::spawn(move || {
        oni_decode::watched_by(Some(watched));
        let at = Instant::now();
        (oni_decode::decode(&raw, 1.0).map(|_| ()), at.elapsed())
    });
    if let Some(after) = after {
        std::thread::sleep(after);
        flag.abandon();
    }
    decode.join().expect("the decode's thread")
}

#[test]
fn a_whole_decode_called_off_stops_long_before_its_end() {
    let Some(raw) = raw() else { return eprintln!("ONI_RAW_DIR names no NEF: a decode called off is not exercised") };
    let (whole, took) = run(raw.clone(), None);
    assert!(whole.is_ok(), "twin: a decode no one calls off runs to its end: {whole:?}");
    let (called_off, stopped) = run(raw, Some(took / 5));
    assert!(called_off.as_ref().is_err_and(oni_decode::DecodeError::is_abandoned), "called off: {called_off:?}");
    assert!(stopped < took * 3 / 4, "stopped after {stopped:?} of a {took:?} decode");
}
