//! The render slot: one job in flight until the GPU has run it and one waiting, a newer one replacing the waiting one.

use super::*;
use crate::latest::{Latest, Taken};

#[derive(Clone)]
pub struct Job {
    pub revision: u64,
    pub path: PathBuf,
    pub negative: Arc<Negative>,
    pub settings: PipelineSettings,
    pub kind: crate::timing::Kind,
    /// When the store asked for it, or the frame was opened, which the end-to-end time starts from.
    pub asked: Instant,
    /// What the canvas shows; none renders the whole preview.
    pub view: Option<View>,
    /// Compare's before, the bar's reset frame with the dust kept, rendered on the same view.
    pub reference: Option<PipelineSettings>,
    /// A gesture holds the frame: the input histograms read the small measuring copy.
    pub held: bool,
    /// A plot over the picture's histogram is on screen, which the whole picture is counted for.
    pub counted: bool,
    /// The levels' and the curves' plots on screen, whose input distributions alone are read.
    pub inputs: [bool; 2],
    /// The Zone System's overlay on screen, measured on the screen named.
    pub zones: Option<crate::display::Screen>,
}

/// A finished render: the texture the display kernel encodes into the canvas.
pub struct Done {
    pub revision: u64,
    pub path: PathBuf,
    pub picture: Source,
    pub kind: crate::timing::Kind,
    pub asked: Instant,
    pub pipeline: Duration,
    /// When it was drawn, `pipeline` after its start.
    pub drawn: Instant,
    /// Where the canvas lays it; none fills the canvas.
    pub placed: Option<Placed>,
    /// Compare's before, the same region as `picture`, so it lies at `placed` too.
    pub before: Option<Source>,
    /// The viewport and canvas `placed` was laid by: a landing lays it again where the view now puts it.
    pub view: Option<(crate::viewport::Viewport, (f64, f64))>,
    /// Rendered lighter, under a moving hand.
    pub coarse: bool,
    /// The print's zones on the same recipe, when the job asked them.
    pub zones: Option<Arc<crate::zones::Zoned>>,
}

/// What the render thread hands back: a render as soon as it is drawn, then, at most once an image
/// interval, the levels' and curves' input distributions, which wait on the GPU for 25 ms or so.
pub enum Delivery {
    /// A failure names its frame, so one that lands after the frame was left is dropped.
    Render(Result<Done, (PathBuf, String)>),
    Inputs { path: PathBuf, inputs: InputHistograms },
    /// The whole picture the histogram counts, made after the canvas's render at the image's cadence.
    Counted { path: PathBuf, picture: Source },
}

/// What the levels and the manual curves are drawn over: the distributions in front of each, none
/// for a plot off screen, which keeps what it last showed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InputHistograms {
    pub levels: Option<oni_measure::histogram::Histogram>,
    pub curves: Option<oni_measure::histogram::Histogram>,
}

/// How long the hand rests before the input histograms are read on the full measuring copy.
const REST: Duration = Duration::from_millis(150);

/// `Negative.measureSmall`'s scale of the measuring copy.
pub(crate) const MEASURE_SMALL: f64 = 0.35;

pub struct Worker {
    slot: Arc<Latest<Job>>,
    /// The photo open: a digital photo's scans ahead are made for it alone, so they stop once another opens.
    open: Arc<std::sync::Mutex<Option<PathBuf>>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Worker {
    pub fn new(mut renderer: Box<dyn Renderer>, deliver: impl Fn(Delivery) + Send + 'static) -> Worker {
        let slot: Arc<Latest<Job>> = Arc::new(Latest::new());
        let shared = slot.clone();
        let open: Arc<std::sync::Mutex<Option<PathBuf>>> = Arc::default();
        let opened = open.clone();
        let is_open = move |path: &PathBuf| opened.lock().is_ok_and(|o| o.as_ref().is_none_or(|o| o == path));
        let thread = std::thread::Builder::new()
            .name("render".into())
            .spawn(move || {
                let mut last_inputs = Instant::now() - Duration::from_secs(1);
                let mut last_counted = last_inputs;
                // The hand's last job, read on the full copy once the hand rests.
                let mut resting: Option<(PathBuf, Arc<Negative>, PipelineSettings, [bool; 2])> = None;
                // A held job drawn on a digital photo's preview scan, rendered again sharp once the hand rests.
                let mut sharpen: Option<Job> = None;
                // A digital photo's last settings drawn, the film's field its hand moved last, and the notches beside
                // it whose scans are made one by one while no job waits.
                let mut drawn_last: Option<(PathBuf, PipelineSettings)> = None;
                let mut moved: Option<(crate::fields::Field, bool)> = None;
                let mut ahead: Option<(PathBuf, Arc<Negative>, Vec<PipelineSettings>)> = None;
                let mut busy = super::busy::Busy::default();
                // The photo whose full scan is under way, made a band at a time while no job waits and the photo is open.
                let mut scanning: Option<PathBuf> = None;
                loop {
                    let (job, sharpening) = loop {
                        let idle = match scanning.is_some() {
                            true => Some(Duration::ZERO),
                            false => (resting.is_some() || sharpen.is_some()).then_some(REST).or(ahead.as_ref().map(|_| Duration::ZERO)),
                        };
                        match shared.take(idle) {
                            Taken::Value(job) => break (job, false),
                            Taken::Closed => return,
                            // One band, then the GPU let finish it, so a job taken next waits behind one band alone; the
                            // last laid, the render it sharpens follows at once.
                            // A photo left lets its full scan go, and the render it would have sharpened.
                            Taken::TimedOut if scanning.as_ref().is_some_and(|path| !is_open(path)) => {
                                renderer.leave_scan();
                                (scanning, sharpen) = (None, None);
                            }
                            Taken::TimedOut if scanning.is_some() => {
                                let more = busy.run("a full scan's band", || renderer.scan_band());
                                busy.run("the GPU finishing a band", || renderer.ran());
                                scanning = scanning.take().filter(|_| more);
                                if scanning.is_none() && let Some(job) = sharpen.take() {
                                    break (Job { held: false, asked: Instant::now(), ..job }, true);
                                }
                            }
                            // The sharp render is asked as the hand rests: its wait and its time to the screen run from then.
                            Taken::TimedOut if sharpen.is_some() => {
                                break (Job { held: false, asked: Instant::now(), ..sharpen.take().expect("a job to sharpen") }, true);
                            }
                            Taken::TimedOut if resting.is_some() => {
                                if let Some((path, negative, settings, wanted)) = resting.take()
                                    && let Some(inputs) = busy.run("the input histograms at rest", || renderer.inputs(&negative, &settings, false, wanted))
                                {
                                    deliver(Delivery::Inputs { path, inputs });
                                }
                            }
                            Taken::TimedOut => {
                                if ahead.as_ref().is_some_and(|(path, _, _)| !is_open(path)) {
                                    ahead = None;
                                }
                                if let Some((_, negative, notches)) = ahead.as_mut()
                                    && !notches.is_empty()
                                {
                                    // One band, then the GPU let finish it: a job taken next waits behind one band alone.
                                    let band = busy.run("a scan ahead's band", || renderer.preload_band(negative, &notches[0]));
                                    if band.is_some() {
                                        busy.run("the GPU finishing a band", || renderer.ran());
                                    }
                                    if band != Some(true) {
                                        notches.remove(0);
                                    }
                                }
                                if ahead.as_ref().is_some_and(|(_, _, n)| n.is_empty()) {
                                    ahead = None;
                                }
                            }
                        }
                    };
                    ahead = None;
                    let started = Instant::now();
                    if let Some(line) = busy.behind(job.kind.word(), job.asked, started) {
                        crate::timing::line(&line);
                    }
                    // A digital photo's full scan is made only once the hand or the pointer rests: the job that
                    // sharpens the last one drawn on the preview's scan alone makes it.
                    sharpen = None;
                    renderer.hold_scan(!sharpening);
                    let done = busy.run("the render before", || renderer.resident(&job.negative, &job.settings, job.view.as_ref())).map(|(picture, placed)| Done {
                        revision: job.revision,
                        path: job.path.clone(),
                        picture,
                        kind: job.kind,
                        asked: job.asked,
                        pipeline: started.elapsed(),
                        drawn: Instant::now(),
                        placed,
                        before: None,
                        view: job.view.as_ref().map(|v| (v.viewport, v.size)),
                        coarse: job.view.as_ref().is_some_and(|v| v.coarse),
                        zones: None,
                    });
                    // Measured before the render is handed over, so the zones laid with it are its own.
                    let zones = match (&done, job.zones) {
                        (Ok(_), Some(screen)) => busy.run("the zones", || renderer.zones(&job.negative, &job.settings, screen)),
                        _ => None,
                    };
                    // The engine keeps the before while what it reads holds; Compare off lets it go.
                    let before = busy.run("Compare's before", || renderer.before(&job.negative, job.reference.as_ref(), job.view.as_ref()));
                    let drawn = done.is_ok();
                    deliver(Delivery::Render(done.map(|d| Done { before, zones, ..d }).map_err(|e| (job.path.clone(), e))));
                    // At the image's own cadence, and always on the last job of a burst; under the hand on
                    // the small copy, the full one read once the hand has rested.
                    let quiet = !shared.waiting();
                    if drawn && job.counted && (quiet || last_counted.elapsed() >= crate::timing::IMAGE_INTERVAL) {
                        last_counted = Instant::now();
                        if let Some(picture) = busy.run("the histogram's count", || renderer.counted(&job.negative, &job.settings)) {
                            deliver(Delivery::Counted { path: job.path.clone(), picture });
                        }
                    }
                    // A held job is never a burst's last, though the next notch may not be waiting yet: it
                    // reads at the image's cadence alone, as each reading holds the next notch 6 ms or more.
                    let due = last_inputs.elapsed() >= crate::timing::IMAGE_INTERVAL || (quiet && !job.held);
                    let wanted = job.inputs.contains(&true);
                    if drawn && wanted && due {
                        last_inputs = Instant::now();
                        if let Some(inputs) = busy.run("the input histograms", || renderer.inputs(&job.negative, &job.settings, job.held, job.inputs)) {
                            deliver(Delivery::Inputs { path: job.path.clone(), inputs });
                        }
                    }
                    if drawn {
                        resting = (job.held && wanted).then(|| (job.path.clone(), job.negative.clone(), job.settings.clone(), job.inputs));
                        match &drawn_last {
                            Some((path, before)) if *path == job.path => moved = super::ahead::touched(before, &job.settings).or(moved),
                            _ => moved = None,
                        }
                        drawn_last = Some((job.path.clone(), job.settings.clone()));
                        // At rest, the scans of the notches beside the hand's are made before it asks for them.
                        if !job.held && job.settings.film().is_some() && is_open(&job.path) {
                            ahead = Some((job.path.clone(), job.negative.clone(), super::ahead::neighbours(&job.settings, moved)));
                        }
                        scanning = renderer.scanning().then(|| job.path.clone());
                        if renderer.provisional() {
                            sharpen = Some(job);
                        }
                    }
                    // The next job waits for the GPU to run this one: taken sooner, it queues behind it there,
                    // and the window's frames behind both, 50 to 100 ms late under a pinch.
                    busy.run("the GPU finishing a render", || renderer.ran());
                }
            })
            .expect("render thread");
        Worker { slot, open, thread: Some(thread) }
    }

    /// Lays `job` in the slot, replacing a job still waiting there.
    pub fn submit(&self, job: Job) {
        self.slot.put(job);
    }

    /// `path` opens: the scans ahead of the photo left are made no more.
    pub fn opening(&self, path: &str) {
        if let Ok(mut open) = self.open.lock() {
            *open = Some(PathBuf::from(path));
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.slot.close();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
