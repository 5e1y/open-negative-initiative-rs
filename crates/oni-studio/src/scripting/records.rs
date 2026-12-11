//! The latency records a bench reads, one JSON object a line in the file `ONI_STUDIO_RECORDS` names, none without it:
//! each step begun, each hand's tick, each value offered to the canvas, each render landed and each frame with the render it
//! shows.

use std::io::{BufWriter, Write};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

type Out = Option<Mutex<BufWriter<std::fs::File>>>;

fn out() -> &'static Out {
    static OUT: OnceLock<Out> = OnceLock::new();
    OUT.get_or_init(|| {
        let path = std::env::var_os("ONI_STUDIO_RECORDS")?;
        std::fs::File::options().create(true).append(true).open(path).ok().map(|f| Mutex::new(BufWriter::new(f)))
    })
}

/// Nanoseconds since the run's first record.
fn now_ns() -> u128 {
    static BASE: OnceLock<Instant> = OnceLock::new();
    BASE.get_or_init(Instant::now).elapsed().as_nanos()
}

/// A record of `kind` about render `seq`, stamped now.
pub fn rec(kind: &str, seq: u64) {
    let Some(out) = out() else { return };
    let t = now_ns();
    let _ = writeln!(out.lock().expect("records"), r#"{{"kind":"{kind}","seq":{seq},"t":{t}}}"#);
}

pub fn flush() {
    if let Some(out) = out() {
        let _ = out.lock().expect("records").flush();
    }
}
