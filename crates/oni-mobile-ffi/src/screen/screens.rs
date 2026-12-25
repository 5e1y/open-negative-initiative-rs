//! The screen's threads and the slots its frames are asked through, the latest view replacing one not yet taken.

use super::ahead::{Ahead, Reader};
use super::*;
use oni_settings::frame::Correction;

/// The screen: the window's canvas, the view the finger lays, and the render thread's slot.
pub(crate) struct Screens {
    pub(super) canvas: Arc<Mutex<Option<Canvas>>>,
    pub(super) look: Arc<Mutex<Look>>,
    pub(super) asked: Arc<Latest<Job>>,
    /// The last job asked, which a gesture asks again on its new view.
    pub(super) last: Arc<Mutex<Option<Job>>>,
    pub(super) whole: Whole,
    /// The photo whose full resolution is asked, as the painter asks it.
    pub(super) building: Arc<Latest<Job>>,
    /// The half decode of the open photo, made once whoever asks it.
    pub(crate) wholes: Wholes,
    pub(super) healing: Arc<Healing>,
    /// The photos to read ahead, the latest list replacing one under way.
    pub(super) ahead: Arc<Latest<Ahead>>,
    /// The photo whose first frame the watcher waits for, plus one; none at zero.
    pub(super) awaited: Arc<AtomicU32>,
    pub(super) watcher: Arc<Mutex<Option<Box<dyn Watcher>>>>,
    /// The surface as configured, for the screen to show while its drawing is checked on phones.
    pub(super) info: Mutex<String>,
    /// Frames laid on the surface since it was attached.
    pub(super) shown: Arc<AtomicU32>,
    /// Whether the row of films to try is on the screen.
    pub(super) tries: Arc<AtomicBool>,
    pub(super) instance: wgpu::Instance,
    pub(super) adapter: wgpu::Adapter,
    pub(super) device: wgpu::Device,
    pub(super) queue: wgpu::Queue,
    /// The display kernel a loupe encodes with, made on its first use.
    pub(super) loupe: Mutex<Option<display::Gpu>>,
    /// The viewer's work in flight, which an export yields to.
    pub viewing: Arc<Viewing>,
    /// The photo the hand asked last: a first frame decoding for one left stops.
    pub asking: crate::asked::Asked,
    pub(super) frames: Arc<Frames>,
    /// How long the person waited lately.
    pub waits: Arc<crate::pace::Waits>,
    /// The photo asked last and when, until its first frame lands.
    pub asked_at: Arc<Mutex<Option<(u32, Instant)>>>,
}

/// The viewer's work in flight: photos opening, and a frame of the screen asked or painting. An export waits on it at
/// each stage a frame reaches, so the photo the hand looks at renders first.
#[derive(Default)]
pub(crate) struct Viewing {
    busy: Mutex<Busy>,
    idle: Condvar,
}

#[derive(Default)]
struct Busy {
    opening: u32,
    /// A frame asked or painting.
    frame: bool,
    /// When the last frame was asked.
    asked: Option<Instant>,
}

impl Busy {
    fn works(&self) -> bool {
        self.opening > 0 || self.frame
    }
}

/// How long after its last frame a hand counts at rest: longer than between two frames of a slow drag.
const REST: Duration = Duration::from_millis(300);

impl Viewing {
    /// A photo opening, its work counted until the guard drops.
    pub fn opening(&self) -> Opening<'_> {
        self.busy.lock().unwrap_or_else(PoisonError::into_inner).opening += 1;
        Opening(self)
    }

    /// A frame asked by `ask`, run under the lock.
    pub(super) fn moved(&self, ask: impl FnOnce()) {
        let mut busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        ask();
        (busy.frame, busy.asked) = (true, Some(Instant::now()));
    }

    /// A frame painted: the viewer's work ends unless another frame is `waiting`, read under the lock `ask` takes.
    pub(super) fn painted(&self, waiting: impl FnOnce() -> bool) {
        let mut busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        if !waiting() {
            busy.frame = false;
            self.idle.notify_all();
        }
    }

    /// Waits while the viewer works, `most` at the longest, so an export never starves.
    pub fn yielded(&self, most: Duration) {
        let busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = self.idle.wait_timeout_while(busy, most, |b| b.works());
    }

    /// Waits while a frame is asked or painting, `most` at the longest; a photo opening is no frame, so the grid laid over
    /// it fills at once.
    pub fn stilled(&self, most: Duration) {
        let busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = self.idle.wait_timeout_while(busy, most, |b| b.frame);
    }

    /// Waits until the hand has rested, however long it moves: what is made ready ahead never slows the frame under it.
    pub fn rested(&self) {
        let mut busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            let left = busy.asked.map_or(Duration::ZERO, |at| REST.saturating_sub(at.elapsed()));
            busy = match (busy.works(), left.is_zero()) {
                (true, _) => self.idle.wait(busy).unwrap_or_else(PoisonError::into_inner),
                (false, false) => self.idle.wait_timeout(busy, left).unwrap_or_else(PoisonError::into_inner).0,
                (false, true) => return,
            };
        }
    }
}

/// A photo opening, counted in the viewer's work while it lives.
pub(crate) struct Opening<'a>(&'a Viewing);

impl Drop for Opening<'_> {
    fn drop(&mut self) {
        let mut busy = self.0.busy.lock().unwrap_or_else(PoisonError::into_inner);
        busy.opening = busy.opening.saturating_sub(1);
        if !busy.works() {
            self.0.idle.notify_all();
        }
    }
}

impl Screens {
    pub fn new(gpu: &Device, engine: Shared, negatives: Negatives, stand_ins: StandIns, caches: PathBuf) -> Screens {
        let (canvas, look, asked): (Arc<Mutex<Option<Canvas>>>, Arc<Mutex<Look>>, Arc<Latest<Job>>) = Default::default();
        let (awaited, watcher): (Arc<AtomicU32>, Arc<Mutex<Option<Box<dyn Watcher>>>>) = Default::default();
        let shown: Arc<AtomicU32> = Arc::default();
        let (whole, last): (Whole, Arc<Mutex<Option<Job>>>) = Default::default();
        let wholes = Wholes { kept: whole.clone(), making: Arc::default(), engine: engine.clone() };
        let healing: Arc<Healing> = Arc::default();
        let (building, ahead): (Arc<Latest<Job>>, Arc<Latest<Ahead>>) = Default::default();
        let viewing: Arc<Viewing> = Arc::default();
        let (short, tries): (Arc<AtomicBool>, Arc<AtomicBool>) = Default::default();
        let asking = crate::asked::Asked::default();
        let frames: Arc<Frames> = Arc::default();
        let waits: Arc<crate::pace::Waits> = Arc::default();
        let asked_at: Arc<Mutex<Option<(u32, Instant)>>> = Arc::default();
        let _ = std::thread::Builder::new().name("whole".into()).spawn({
            let (building, wholes, asked, canvas, last, short) = (building.clone(), wholes.clone(), asked.clone(), canvas.clone(), last.clone(), short.clone());
            move || build_wholes(&building, &wholes, &asked, (&canvas, &last), &short)
        });
        let healer = Healer {
            healing: healing.clone(),
            wholes: wholes.clone(),
            engine: engine.clone(),
            apart: stand_ins.engine.clone(),
            viewing: viewing.clone(),
            negatives: negatives.clone(),
            asked: asked.clone(),
            last: last.clone(),
            frames: frames.clone(),
            caches,
        };
        let _ = std::thread::Builder::new().name("heal".into()).spawn(move || healer.run());
        let _ = std::thread::Builder::new().name("ahead".into()).spawn({
            let ahead = ahead.clone();
            let reader = Reader { viewing: viewing.clone(), waits: waits.clone(), stand_ins, engine: engine.clone(), negatives: negatives.clone() };
            move || reader.read_ahead(&ahead)
        });
        let mut painter = Painter {
            device: gpu.device.clone(),
            queue: gpu.queue.clone(),
            engine,
            negatives,
            display: display::Gpu::new(&gpu.device),
            blit: None,
            targets: Default::default(),
            whole: whole.clone(),
            building: building.clone(),
            canvas: canvas.clone(),
            look: look.clone(),
            asked: asked.clone(),
            shown: shown.clone(),
            timed_out: false,
            in_flight: None,
            encoded: None,
            fitted: None,
            landing: None,
            short: short.clone(),
            definition: Default::default(),
            rest: Rest { tries: tries.clone(), ..Rest::default() },
        };
        let (awaits, told, working, asked_last, counted, timed, since) = (awaited.clone(), watcher.clone(), viewing.clone(), asking.clone(), frames.clone(), waits.clone(), asked_at.clone());
        // A wgpu error is told to the person, whose phone shows no log: a frame it voided stays black, its clear too.
        let told_wgpu = watcher.clone();
        gpu.device.on_uncaptured_error(Arc::new(move |e: wgpu::Error| {
            let reason = format!("wgpu: {e}");
            oni_engine::timing::line(&reason);
            if let Some(w) = told_wgpu.lock().ok().as_ref().and_then(|w| w.as_ref()) {
                w.refused(reason);
            }
        }));
        let _ = std::thread::Builder::new().name("screen".into()).spawn(move || {
            loop {
                let job = painter.awaited();
                // A panic ends its frame, not the screen: this thread is the only one that paints.
                painter.timed_out = false;
                // A frame's decode is wanted while its photo is the one asked, the photo the hand moved to opening next.
                let watched = crate::asked::Watched::by(&asked_last.of(job.photo));
                let painted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let painted = painter.paint(&job)?;
                    if matches!(painted, Painted::Laid(..)) {
                        painter.ready(&job)?;
                        painter.rests(&job);
                    }
                    Ok(painted)
                })).unwrap_or_else(|p| {
                    // What the frame held half built goes with it; the canvas and the view stay whole, so the next frame paints.
                    painter.blit = None;
                    painter.targets = Default::default();
                    (painter.encoded, painter.fitted, painter.landing) = (None, None, None);
                    painter.canvas.clear_poison();
                    painter.look.clear_poison();
                    Err(format!("The screen's frame panicked: {}", said(p.as_ref())))
                });
                drop(watched);
                // The next job is taken once this frame ran, so notches asked meanwhile give way to the newest, never
                // queued behind it on the GPU, and a frame counts painted once it truly is.
                if let Some(index) = painter.in_flight.take() {
                    let _ = oni_graph::ran(&painter.device, &index);
                }
                if let (Some(at), Ok(Painted::Laid(..))) = (job.edited, &painted) {
                    timed.took(crate::pace::Wait::Edit, at.elapsed());
                }
                // The viewer's work ends with the last frame asked; a frame asked again below is the compositor's, not the hand's.
                working.painted(|| painter.asked.waiting());
                // A frame the compositor gave no image for in its second is asked again, unless a newer one waits.
                if painter.timed_out && !painter.asked.waiting() {
                    painter.asked.put(job.clone());
                }
                if !matches!(painted, Ok(Painted::Unseen)) {
                    counted.painted.fetch_max(job.serial, Ordering::AcqRel);
                }
                match painted {
                    Ok(Painted::Laid(moved, first)) => {
                        let watcher = told.lock().ok();
                        let watcher = watcher.as_ref().and_then(|w| w.as_ref());
                        if let (Some(shown), Some(w)) = (moved, watcher) {
                            w.displayed(shown);
                        }
                        if let (Some((width, height)), Some(w)) = (first, watcher) {
                            w.presented(width, height);
                        }
                        if awaits.compare_exchange(job.photo + 1, 0, Ordering::AcqRel, Ordering::Relaxed).is_ok()
                            && let Some(w) = watcher
                        {
                            w.landed(job.photo);
                            let asked = since.lock().unwrap_or_else(PoisonError::into_inner).take_if(|(photo, _)| *photo == job.photo);
                            if let Some((_, at)) = asked {
                                timed.took(crate::pace::Wait::Open, at.elapsed());
                            }
                        }
                    }
                    Ok(Painted::Unseen) => {}
                    // A photo that cannot render is not waited for: the screen shows its ground and the strip goes on.
                    // A decode called off as its photo was left says nothing: the photo asked since paints next.
                    Err(e) if e.is_empty() => {}
                    Err(e) => {
                        oni_engine::timing::line(&format!("screen: {e}"));
                        if let Some(w) = told.lock().ok().as_ref().and_then(|w| w.as_ref()) {
                            w.refused(e.clone());
                        }
                        if awaits.compare_exchange(job.photo + 1, 0, Ordering::AcqRel, Ordering::Relaxed).is_ok()
                            && let Some(w) = told.lock().ok().as_ref().and_then(|w| w.as_ref())
                        {
                            w.landed(job.photo);
                        }
                    }
                }
            }
        });
        Screens {
            canvas,
            look,
            asked,
            last,
            whole,
            building,
            wholes,
            healing,
            ahead,
            awaited,
            watcher,
            info: Mutex::default(),
            shown,
            tries,
            instance: gpu.instance.clone(),
            adapter: gpu.adapter.clone(),
            device: gpu.device.clone(),
            queue: gpu.queue.clone(),
            loupe: Mutex::default(),
            viewing,
            asking,
            frames,
            waits,
            asked_at,
        }
    }

    /// The full resolution let go, as another photo opens or the system runs short of memory: about 8 bytes a pixel.
    pub fn release(&self) {
        if let Ok(mut whole) = self.whole.lock() {
            *whole = None;
        }
    }

    /// `ahead` made ready behind the hand, in place of any list under way.
    pub fn read_ahead(&self, ahead: Ahead) {
        self.ahead.put(ahead);
    }

    /// Waits until every correction laid so far shows, or cannot.
    pub fn healed(&self) {
        self.healing.healed();
    }

    /// Whether each of `corrections`, laid on `settings`, shows or cannot.
    pub fn settled(&self, settings: &PipelineSettings, corrections: &[Correction]) -> bool {
        self.healing.settled(settings, corrections)
    }

    /// The patches of `corrections`, which a hand may lay on the photo at `path`, made ahead behind it; none ends it.
    pub fn heal_ahead(&self, path: &str, corrections: Vec<Correction>) {
        self.healing.ready(path, corrections);
        if let Some(job) = self.last.lock().ok().and_then(|l| l.clone()).filter(|j| *j.path == *path) {
            self.healing.ask(&job);
        }
    }

    /// What tells the watcher that a roll's photos have all said their proportions, from any thread.
    pub fn shared(&self) -> impl FnOnce() + Send + 'static {
        let watcher = self.watcher.clone();
        move || {
            if let Some(w) = watcher.lock().ok().as_ref().and_then(|w| w.as_ref()) {
                w.shared();
            }
        }
    }

    /// `why` told to the watcher.
    pub fn refuse(&self, why: String) {
        if let Some(w) = self.watcher.lock().ok().as_ref().and_then(|w| w.as_ref()) {
            w.refused(why);
        }
    }

    /// Where photo `index` of `full` pixels, turned by `turn`, would lie once opened as `opened` lays it; the view unmoved.
    pub(crate) fn placed(&self, index: u32, full: Option<(f64, f64)>, turn: Turn, keep: bool) -> Option<Displayed> {
        let mut look = self.look();
        look.opened(index, full, turn, keep);
        look.displayed()
    }

    pub(super) fn ask(&self, mut job: Job) {
        job.serial = self.frames.asked.fetch_add(1, Ordering::AcqRel) + 1;
        job.patches = self.healing.made.load(Ordering::Acquire);
        if let Ok(mut last) = self.last.lock() {
            *last = Some(job.clone());
        }
        self.healing.ask(&job);
        // Asked under the viewer's lock, so the painter never reads the queue empty between this job and its mark.
        self.viewing.moved(|| self.asked.put(job));
    }

    /// Where the photo now lies told to the watcher, once each time it moves.
    pub fn tell(&self) {
        let moved = self.look.lock().ok().and_then(|mut look| look.moved());
        if let (Some(at), Some(w)) = (moved, self.watcher.lock().ok().as_ref().and_then(|w| w.as_ref())) {
            w.displayed(at);
        }
    }

    /// The last job asked again on the view as it now stands.
    pub(super) fn again(&self, coarse: bool) {
        let look = self.look();
        let Some(job) = self.last.lock().ok().and_then(|l| l.clone()) else {
            return;
        };
        // A reference of another kind, or of none, is made again from the settings the job lays.
        let kept = job.before.filter(|_| job.without == look.without);
        let before = look.compares().then(|| kept.unwrap_or_else(|| Arc::new(reference(look.without.as_deref(), &job.settings))));
        let (without, split) = (look.without.clone(), look.split());
        let (viewport, stage, canvas, mat) = (look.viewport, look.stage, look.canvas, look.mat);
        self.ask(Job { viewport, stage, canvas, mat, coarse, edit: false, edited: None, before, without, blend: look.compare as f32, split, to: look.to, ..job });
    }

    pub(super) fn look(&self) -> Look {
        self.look.lock().map(|l| l.clone()).unwrap_or_default()
    }

    pub(super) fn view(&self, change: impl FnOnce(&mut Look)) {
        if let Ok(mut look) = self.look.lock() {
            change(&mut look);
        }
    }
}
