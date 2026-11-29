//! A digital photo's scans ahead are made for the photo open alone: another opening stops them.

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Renders on the engine and counts the scans ahead it is asked, each taking a scan's time.
struct Counting(Shared, Arc<AtomicUsize>);

impl Renderer for Counting {
    fn resident(&mut self, negative: &Negative, settings: &PipelineSettings, view: Option<&View>) -> Result<(Source, Option<Placed>), String> {
        self.0.resident(negative, settings, view)
    }

    fn preload(&mut self, _: &Negative, _: &PipelineSettings) -> bool {
        std::thread::sleep(Duration::from_millis(30));
        self.1.fetch_add(1, Ordering::SeqCst);
        true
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
    std::thread::sleep(Duration::from_millis(1500));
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
