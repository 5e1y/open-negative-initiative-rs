//! A digital photo's scans ahead are made for the photo open alone: another opening stops them.

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Renders on the engine and counts the scans ahead it is asked, each taking a scan's time; each render costs the CPU
/// and then the GPU `slow` more, as on a machine a digital photo's render takes seconds.
struct Counting(Shared, Arc<AtomicUsize>, Duration, Option<Instant>);

impl Renderer for Counting {
    fn resident(&mut self, negative: &Negative, settings: &PipelineSettings, view: Option<&View>) -> Result<(Source, Option<Placed>), String> {
        std::thread::sleep(self.2);
        self.3 = Some(Instant::now() + self.2);
        self.0.resident(negative, settings, view)
    }

    fn preload_band(&mut self, _: &Negative, _: &PipelineSettings) -> Option<bool> {
        std::thread::sleep(Duration::from_millis(30));
        self.1.fetch_add(1, Ordering::SeqCst);
        Some(false)
    }

    fn ran(&mut self) {
        if let Some(end) = self.3.take() {
            std::thread::sleep(end.saturating_duration_since(Instant::now()));
        }
        self.0.ran();
    }
}

fn rest() -> PipelineSettings {
    PipelineSettings::rest(oni_settings::ConversionMode::Digital, true).picking(oni_settings::VirtualStock::NEUTRAL)
}

/// The scans ahead made after a digital photo's render at rest of `slow` more, another photo opened at once when
/// `another`; the photo staying open waits for them all, a minute at most.
fn made_ahead(another: bool, slow: Duration) -> Option<usize> {
    let engine = Engine::shared(&Device::open().ok()?);
    let decoded = Decoded { linear: Linear { width: 8, height: 8, pixels: vec![[0.3, 0.2, 0.1, 1.0]; 64] }, full_width: 8.0, undeclared: None, seed: [0, 0] };
    let negative = Arc::new(engine.prepare(decoded).ok()?);
    let made = Arc::new(AtomicUsize::new(0));
    let (tx, rx) = std::sync::mpsc::channel();
    let worker = Worker::new(Box::new(Counting(engine, made.clone(), slow, None)), move |d| {
        if let Delivery::Render(_) = d {
            let _ = tx.send(());
        }
    });
    worker.opening("a.RW2");
    let (kind, asked) = (crate::timing::Kind::Open, Instant::now());
    worker.submit(Job { revision: 1, path: "a.RW2".into(), negative, settings: rest(), kind, asked, view: None, reference: None, held: false, counted: false, inputs: [false; 2], zones: None });
    rx.recv_timeout(Duration::from_secs(60)).ok()?;
    if another {
        worker.opening("b.RW2");
        std::thread::sleep(Duration::from_millis(1500) * super::tests::stretch());
    }
    let notches = super::ahead::neighbours(&rest(), None).len();
    let start = Instant::now();
    while !another && made.load(Ordering::SeqCst) < notches && start.elapsed() < Duration::from_secs(60) {
        std::thread::sleep(Duration::from_millis(20));
    }
    Some(made.load(Ordering::SeqCst))
}

#[test]
fn another_photo_opened_stops_the_scans_ahead_of_the_one_left() {
    let (Some(stayed), Some(left)) = (made_ahead(false, Duration::ZERO), made_ahead(true, Duration::ZERO)) else { return eprintln!("no adapter: the scans ahead are not exercised") };
    let notches = super::ahead::neighbours(&rest(), None).len();
    assert!(notches > 1);
    assert_eq!(stayed, notches, "twin: the photo staying open has every notch beside it made ahead");
    assert!(left <= 1, "{left} scans ahead made for the photo left, the one under way aside");
}

/// On a machine whose render of a digital photo takes a second of CPU and a second of GPU, the notches beside it are
/// still made ahead once it lands; twin, another photo opened then has none made.
#[test]
fn a_slow_render_still_has_its_scans_ahead_made() {
    let slow = Duration::from_secs(1);
    let (Some(stayed), Some(left)) = (made_ahead(false, slow), made_ahead(true, slow)) else { return eprintln!("no adapter: the scans ahead are not exercised") };
    assert_eq!(stayed, super::ahead::neighbours(&rest(), None).len(), "every notch beside a slow render made ahead");
    assert!(left <= 1, "twin: {left} scans ahead made for the photo left");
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
