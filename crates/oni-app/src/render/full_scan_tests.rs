//! A digital photo's full scans are kept by their recipe and by their photo: Compare's before and the after each get
//! theirs at rest, and a photo left lets its scan under way go.

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

fn photo(engine: &mut Engine, grey: f32) -> (Negative, Source) {
    let (fw, fh) = (1200usize, 800usize);
    let gradient = |w: usize, h: usize| (0..w * h).map(|i| [grey + 0.5 * (i % w) as f32 / w as f32, 0.3, 0.4, 1.0]).collect::<Vec<_>>();
    let decoded = |w: usize, h: usize| Decoded { linear: Linear { width: w, height: h, pixels: gradient(w, h) }, full_width: fw as f64, undeclared: None, seed: [0, 0] };
    (engine.prepare(decoded(300, 200)).unwrap(), engine.full(decoded(fw, fh)).unwrap())
}

/// The neutral film with no halation: one GPU serves every check of the process, and a software adapter's wide glow
/// on full scans would hold the others' waits on it for minutes.
fn rest() -> PipelineSettings {
    let mut s = PipelineSettings::rest(oni_settings::ConversionMode::Digital, true).picking(oni_settings::VirtualStock::NEUTRAL);
    s.halation.amount = 0.0;
    s
}

/// Compare on a digital photo at 100 %, its grain moved from the before's: as the worker does at rest, the after then
/// the before rendered and every band made, round after round, until both sides read their own full scan.
#[test]
fn compare_s_before_and_the_after_each_get_their_full_scan_at_rest() {
    let Ok(device) = Device::open() else { return eprintln!("no adapter: Compare's full scans are not exercised") };
    let mut engine = Engine::on(&device);
    let (negative, full) = photo(&mut engine, 0.2);
    let after = crate::fields::Field::GrainAmount.knob().set(&rest(), 0.3783);
    let at = View { viewport: crate::viewport::Viewport { scale: Some(1.0), offset: (0.0, 0.0) }, size: (600.0, 400.0), full: Some(full), coarse: false };
    let mut sharp = None;
    for round in 0..6 {
        engine.hold_scan(false);
        let (_, placed) = engine.resident(&negative, &after, Some(&at)).unwrap();
        engine.before(&negative, Some(&rest()), Some(&at)).unwrap();
        if round == 0 {
            assert!(engine.provisional(), "twin: the first rest has its full scans to make");
        }
        if placed.unwrap().at_full_resolution && !engine.provisional() {
            sharp = Some(round);
            break;
        }
        while engine.scan_band().unwrap() {}
    }
    assert!(sharp.is_some_and(|r| r <= 2), "both sides sharp within three rests: {sharp:?}");
}

/// A digital photo's full scan under way stops as another photo renders; twin, the photo itself rendered again keeps it.
#[test]
fn another_photo_rendered_lets_the_full_scan_under_way_go() {
    let Ok(device) = Device::open() else { return eprintln!("no adapter: the full scan under way is not exercised") };
    let mut engine = Engine::on(&device);
    let (a, full) = photo(&mut engine, 0.2);
    let at = View { viewport: crate::viewport::Viewport { scale: Some(1.0), offset: (0.0, 0.0) }, size: (600.0, 400.0), full: Some(full), coarse: false };
    engine.hold_scan(false);
    engine.resident(&a, &rest(), Some(&at)).unwrap();
    assert!(engine.scanning(), "A's full scan under way");
    engine.resident(&a, &rest(), Some(&at)).unwrap();
    assert!(engine.scanning(), "twin: A rendered again keeps its scan going");
    let (b, _) = photo(&mut engine, 0.4);
    engine.resident(&b, &PipelineSettings::default(), None).unwrap();
    assert!(!engine.scanning(), "B, a scanned negative, lets A's scan go");
}

/// Counts the bands it is asked, a scan of `bands` under way, and whether it was let go.
struct Banding(Shared, Arc<AtomicUsize>, Arc<AtomicUsize>, usize);

impl Renderer for Banding {
    fn resident(&mut self, negative: &Negative, settings: &PipelineSettings, view: Option<&View>) -> Result<(Source, Option<Placed>), String> {
        self.0.resident(negative, settings, view)
    }

    fn scanning(&mut self) -> bool {
        self.1.load(Ordering::SeqCst) < self.3 && self.2.load(Ordering::SeqCst) == 0
    }

    fn scan_band(&mut self) -> bool {
        std::thread::sleep(Duration::from_millis(20));
        self.1.fetch_add(1, Ordering::SeqCst) + 1 < self.3
    }

    fn leave_scan(&mut self) {
        self.2.fetch_add(1, Ordering::SeqCst);
    }

    fn ran(&mut self) {
        self.0.ran();
    }
}

/// The bands made after a photo's render starts its full scan of 40 bands, another photo opened at once when `another`.
fn banded(another: bool) -> Option<(usize, usize)> {
    let engine = Engine::shared(&Device::open().ok()?);
    let decoded = Decoded { linear: Linear { width: 8, height: 8, pixels: vec![[0.3, 0.2, 0.1, 1.0]; 64] }, full_width: 8.0, undeclared: None, seed: [0, 0] };
    let negative = Arc::new(engine.prepare(decoded).ok()?);
    let (bands, left) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let (tx, rx) = std::sync::mpsc::channel();
    let worker = Worker::new(Box::new(Banding(engine, bands.clone(), left.clone(), 40)), move |d| {
        if let Delivery::Render(_) = d {
            let _ = tx.send(());
        }
    });
    worker.opening("a.RW2");
    let (kind, asked) = (crate::timing::Kind::Open, Instant::now());
    let settings = PipelineSettings::default();
    worker.submit(Job { revision: 1, path: "a.RW2".into(), negative, settings, kind, asked, view: None, reference: None, held: false, counted: false, inputs: [false; 2], zones: None });
    rx.recv_timeout(Duration::from_secs(60)).ok()?;
    if another {
        worker.opening("b.RW2");
    }
    // Forty bands of 20 ms behind a render the worker waits on: a software adapter's render takes seconds.
    std::thread::sleep(Duration::from_millis(1500) * super::tests::stretch());
    Some((bands.load(Ordering::SeqCst), left.load(Ordering::SeqCst)))
}

#[test]
fn another_photo_opened_stops_the_full_scan_of_the_one_left() {
    let (Some((stayed, _)), Some((made, left))) = (banded(false), banded(true)) else { return eprintln!("no adapter: the worker's bands are not exercised") };
    assert_eq!(stayed, 40, "twin: the photo staying open has its whole scan made");
    assert!(made <= 1 && left == 1, "{made} bands made for the photo left, its scan let go {left} times");
}
