//! A digital photo's scans ahead are made for the photo open alone: another opening stops them.

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Renders on the engine and counts the scans ahead it is asked, each taking a scan's time.
struct Counting(Shared, Arc<AtomicUsize>);

impl Renderer for Counting {
    fn resident(&mut self, negative: &Negative, settings: &PipelineSettings, view: Option<&View>) -> Result<(Source, Option<Placed>), String> {
        self.0.resident(negative, settings, view)
    }

    fn preload_band(&mut self, _: &Negative, _: &PipelineSettings) -> Option<bool> {
        std::thread::sleep(Duration::from_millis(30));
        self.1.fetch_add(1, Ordering::SeqCst);
        Some(false)
    }

    fn ran(&mut self) {
        self.0.ran();
    }
}

fn rest() -> PipelineSettings {
    PipelineSettings::rest(oni_settings::ConversionMode::Digital, true).picking(oni_settings::VirtualStock::NEUTRAL)
}

/// The scans ahead made after a digital photo's render at rest, another photo opened at once when `another`.
fn made_ahead(another: bool) -> Option<usize> {
    let engine = Engine::shared(&Device::open().ok()?);
    let decoded = Decoded { linear: Linear { width: 8, height: 8, pixels: vec![[0.3, 0.2, 0.1, 1.0]; 64] }, full_width: 8.0, undeclared: None, seed: [0, 0] };
    let negative = Arc::new(engine.prepare(decoded).ok()?);
    let made = Arc::new(AtomicUsize::new(0));
    let (tx, rx) = std::sync::mpsc::channel();
    let worker = Worker::new(Box::new(Counting(engine, made.clone())), move |d| {
        if let Delivery::Render(_) = d {
            let _ = tx.send(());
        }
    });
    worker.opening("a.RW2");
    let (kind, asked) = (crate::timing::Kind::Open, Instant::now());
    worker.submit(Job { revision: 1, path: "a.RW2".into(), negative, settings: rest(), kind, asked, view: None, reference: None, held: false, counted: false, inputs: [false; 2] });
    rx.recv_timeout(Duration::from_secs(60)).ok()?;
    if another {
        worker.opening("b.RW2");
    }
    std::thread::sleep(Duration::from_millis(1500) * super::tests::stretch());
    Some(made.load(Ordering::SeqCst))
}

#[test]
fn another_photo_opened_stops_the_scans_ahead_of_the_one_left() {
    let (Some(stayed), Some(left)) = (made_ahead(false), made_ahead(true)) else { return eprintln!("no adapter: the scans ahead are not exercised") };
    let notches = super::ahead::neighbours(&rest(), None).len();
    assert!(notches > 1);
    assert_eq!(stayed, notches, "twin: the photo staying open has every notch beside it made ahead");
    assert!(left <= 1, "{left} scans ahead made for the photo left, the one under way aside");
}

/// A digital photo's scan ahead is made a band at a time, the notch beside rendered from it as from one made on its own.
#[test]
fn a_scan_ahead_is_made_a_band_at_a_time() {
    let Ok(device) = Device::open() else { return eprintln!("no adapter: the scan ahead's bands are not exercised") };
    let mut engine = Engine::on(&device);
    let (w, h) = (3000usize, 2000usize);
    let pixels = (0..w * h).map(|i| [0.2 + 0.5 * (i % w) as f32 / w as f32, 0.3, 0.4, 1.0]).collect();
    let negative = engine.prepare(Decoded { linear: Linear { width: w, height: h, pixels }, full_width: w as f64, undeclared: None, seed: [0, 0] }).unwrap();
    let mut s = rest();
    (s.halation.amount, s.halation.size) = (0.31, 200.0);
    let mut bands = 0;
    while engine.preload_band(&negative, &s).unwrap() == Some(true) {
        bands += 1;
    }
    let (pw, ph) = negative.size();
    assert!(bands + 1 >= (pw * ph / 1_000_000) as usize && bands > 0, "at most a million pixels a band: {} bands", bands + 1);
    assert_eq!(engine.preload_band(&negative, &s).unwrap(), None, "twin: a scan made ahead is not made again");
}
