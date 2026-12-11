//! The editor's engine stays free: an export on an engine apart costs its renders a submission at most, the launch's
//! prewarm a variant.
use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Instant;

/// A 12 MP frame of a ramp, the size an export renders whole.
fn decoded() -> Decoded {
    let (w, h) = (4000usize, 3000usize);
    let pixels = (0..w * h).map(|i| [0.1 + (i % w) as f32 / w as f32 * 0.8, 0.4, 0.6, 1.0]).collect();
    Decoded { linear: Linear { width: w, height: h, pixels }, full_width: w as f64, undeclared: None, seed: [0, 0] }
}

fn spread(holds: &[Duration]) -> String {
    let mut ms: Vec<f64> = holds.iter().map(|d| d.as_secs_f64() * 1000.0).collect();
    ms.sort_by(f64::total_cmp);
    let at = |q: f64| ms[((ms.len() - 1) as f64 * q).round() as usize];
    format!("{} holds, median {:.1} ms, p99 {:.1} ms, longest {:.1} ms", ms.len(), at(0.5), at(0.99), at(1.0))
}

/// Each lock of the editor's engine while `busy` runs on another thread: how long each waited.
fn locks_during(shared: &Shared, busy: impl FnOnce() + Send + 'static) -> (Vec<Duration>, Duration) {
    let done = Arc::new(AtomicBool::new(false));
    let (flag, started) = (done.clone(), Instant::now());
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(());
        busy();
        flag.store(true, Ordering::Release);
    });
    rx.recv().unwrap();
    let mut waits = Vec::new();
    while !done.load(Ordering::Acquire) {
        let asked = Instant::now();
        drop(shared.lock().unwrap());
        waits.push(asked.elapsed());
        std::thread::sleep(Duration::from_millis(8));
    }
    (waits, started.elapsed())
}

/// An export on an engine apart leaves the editor's engine free: its renders wait a submission, never
/// the export's whole frame.
#[test]
fn an_export_on_an_engine_apart_leaves_the_editors_engine_free() {
    let Ok(device) = Device::open() else {
        eprintln!("no adapter: the engine apart is not exercised");
        return;
    };
    let shared = Engine::shared(&device);
    let settings = engine::prewarm::busy();
    let apart = shared.apart().unwrap();
    let rendering = settings.clone();
    let (waits, took) = locks_during(&shared, move || {
        let mut e = apart.lock().unwrap();
        crate::export::render_full(&mut e, decoded(), &rendering).unwrap();
    });
    let longest = waits.iter().max().copied().unwrap_or_default();
    println!("export apart {:.0} ms; {}", took.as_secs_f64() * 1000.0, spread(&waits));
    assert!(waits.len() >= 5, "the render was too short to judge: {took:?}");
    assert!(longest < Duration::from_millis(50) * super::tests::stretch(), "the editor's engine waited {longest:?} during an export apart");

    // Twin: the export on the editor's own engine makes its lock wait the whole render.
    let exporting = shared.clone();
    let (waits, took) = locks_during(&shared, move || {
        let mut e = exporting.lock().unwrap();
        crate::export::render_full(&mut e, decoded(), &settings).unwrap();
    });
    let longest = waits.iter().max().copied().unwrap_or_default();
    println!("twin: export shared {:.0} ms; {}", took.as_secs_f64() * 1000.0, spread(&waits));
    assert!(longest > took / 2, "the twin's shared lock went unseen: {longest:?} of {took:?}");
}

/// The window's first locks during the launch prewarm wait one variant, not the whole compilation:
/// the prewarm still runs once the lock is granted.
#[test]
fn a_lock_during_the_prewarm_waits_one_variant_not_the_whole_prewarm() {
    let Ok(device) = Device::open() else {
        eprintln!("no adapter: the prewarm's locks are not exercised");
        return;
    };
    // How long the prewarm ran after a lock asked 20 ms in was granted.
    let left = |whole: bool| {
        let shared = Engine::shared(&device);
        let warming = shared.clone();
        let (tx, rx) = mpsc::channel();
        let warm = std::thread::spawn(move || {
            if whole {
                let mut e = warming.lock().unwrap();
                let _ = tx.send(());
                e.prewarm();
            } else {
                let _ = tx.send(());
                warming.prewarm();
            }
            Instant::now()
        });
        rx.recv().unwrap();
        std::thread::sleep(Duration::from_millis(20));
        drop(shared.lock().unwrap());
        let granted = Instant::now();
        warm.join().unwrap().saturating_duration_since(granted)
    };
    let after = left(false);
    println!("the prewarm ran {:.0} ms past the lock", after.as_secs_f64() * 1000.0);
    assert!(after > Duration::from_millis(10), "the lock waited for the whole prewarm");
    // Twin: the engine held for the whole prewarm grants the lock only once it ends.
    let after = left(true);
    println!("twin: the prewarm ran {:.0} ms past the lock", after.as_secs_f64() * 1000.0);
    assert!(after < Duration::from_millis(10), "the twin's whole-prewarm lock went unseen: {after:?}");
}
