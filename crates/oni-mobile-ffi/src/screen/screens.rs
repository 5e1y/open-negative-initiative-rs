//! The screen's threads and the slots its frames are asked through, the latest view replacing one not yet taken.

use super::*;

/// The screen: the window's canvas, the view the finger lays, and the render thread's slot.
pub(crate) struct Screens {
    pub(super) canvas: Arc<Mutex<Option<Canvas>>>,
    pub(super) look: Arc<Mutex<Look>>,
    pub(super) asked: Arc<Latest<Job>>,
    /// The last job asked, which a gesture asks again on its new view.
    pub(super) last: Arc<Mutex<Option<Job>>>,
    pub(super) whole: Whole,
    /// The half decode of the open photo, made once whoever asks it.
    pub(crate) wholes: Wholes,
    pub(super) healing: Arc<Healing>,
    /// The photos to decode ahead, the latest list replacing one not yet taken.
    pub(super) ahead: Arc<Latest<Vec<String>>>,
    /// The photo whose first frame the watcher waits for, plus one; none at zero.
    pub(super) awaited: Arc<AtomicU32>,
    pub(super) watcher: Arc<Mutex<Option<Box<dyn Watcher>>>>,
    /// The surface as configured, for the screen to show while its drawing is checked on phones.
    pub(super) info: Mutex<String>,
    /// Frames laid on the surface since it was attached.
    pub(super) shown: Arc<AtomicU32>,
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
}

/// The viewer's work in flight: photos opening, and a frame of the screen asked or painting. An export waits on it at
/// each stage a frame reaches, so the photo the hand looks at renders first.
#[derive(Default)]
pub(crate) struct Viewing {
    busy: Mutex<(u32, bool)>,
    idle: Condvar,
}

impl Viewing {
    /// A photo opening, its work counted until the guard drops.
    pub fn opening(&self) -> Opening<'_> {
        self.busy.lock().unwrap_or_else(PoisonError::into_inner).0 += 1;
        Opening(self)
    }

    /// A frame painted: the viewer's work ends unless another frame is `waiting`, read under the lock `ask` takes.
    pub(super) fn painted(&self, waiting: impl FnOnce() -> bool) {
        let mut busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        if !waiting() {
            busy.1 = false;
            if busy.0 == 0 {
                self.idle.notify_all();
            }
        }
    }

    /// Waits while the viewer works, `most` at the longest, so an export never starves.
    pub fn yielded(&self, most: std::time::Duration) {
        let busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = self.idle.wait_timeout_while(busy, most, |b| b.0 > 0 || b.1);
    }
}

/// A photo opening, counted in the viewer's work while it lives.
pub(crate) struct Opening<'a>(&'a Viewing);

impl Drop for Opening<'_> {
    fn drop(&mut self) {
        let mut busy = self.0.busy.lock().unwrap_or_else(PoisonError::into_inner);
        busy.0 = busy.0.saturating_sub(1);
        if busy.0 == 0 && !busy.1 {
            self.0.idle.notify_all();
        }
    }
}

impl Screens {
    pub fn new(gpu: &Device, engine: Shared, negatives: Negatives, caches: PathBuf) -> Screens {
        let (canvas, look, asked): (Arc<Mutex<Option<Canvas>>>, Arc<Mutex<Look>>, Arc<Latest<Job>>) = Default::default();
        let (awaited, watcher): (Arc<AtomicU32>, Arc<Mutex<Option<Box<dyn Watcher>>>>) = Default::default();
        let shown: Arc<AtomicU32> = Arc::default();
        let (whole, last): (Whole, Arc<Mutex<Option<Job>>>) = Default::default();
        let wholes = Wholes { kept: whole.clone(), making: Arc::default(), engine: engine.clone() };
        let healing: Arc<Healing> = Arc::default();
        let (building, ahead): (Arc<Latest<Job>>, Arc<Latest<Vec<String>>>) = Default::default();
        let viewing: Arc<Viewing> = Arc::default();
        let asking = crate::asked::Asked::default();
        let frames: Arc<Frames> = Arc::default();
        let _ = std::thread::Builder::new().name("whole".into()).spawn({
            let (building, wholes, asked, canvas, last) = (building.clone(), wholes.clone(), asked.clone(), canvas.clone(), last.clone());
            move || build_wholes(&building, &wholes, &asked, &canvas, &last)
        });
        let healer = Healer { healing: healing.clone(), wholes: wholes.clone(), engine: engine.clone(), negatives: negatives.clone(), asked: asked.clone(), last: last.clone(), frames: frames.clone(), caches };
        let _ = std::thread::Builder::new().name("heal".into()).spawn(move || healer.run());
        let _ = std::thread::Builder::new().name("ahead".into()).spawn({
            let ahead = ahead.clone();
            move || read_ahead(&ahead)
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
            building,
            canvas: canvas.clone(),
            look: look.clone(),
            asked: asked.clone(),
            shown: shown.clone(),
            timed_out: false,
            in_flight: None,
            encoded: None,
        };
        let (waits, told, working, asked_last, counted) = (awaited.clone(), watcher.clone(), viewing.clone(), asking.clone(), frames.clone());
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
                let Taken::Value(job) = painter.asked.take(None) else {
                    continue;
                };
                // A panic ends its frame, not the screen: this thread is the only one that paints.
                painter.timed_out = false;
                // A frame's decode is wanted while its photo is the one asked, the photo the hand moved to opening next.
                let watched = crate::asked::Watched::by(&asked_last.of(job.photo));
                let painted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| painter.paint(&job))).unwrap_or_else(|p| {
                    // What the frame held half built goes with it; the canvas and the view stay whole, so the next frame paints.
                    painter.blit = None;
                    painter.targets = Default::default();
                    painter.encoded = None;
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
                        if waits.compare_exchange(job.photo + 1, 0, Ordering::AcqRel, Ordering::Relaxed).is_ok()
                            && let Some(w) = watcher
                        {
                            w.landed(job.photo);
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
                        if waits.compare_exchange(job.photo + 1, 0, Ordering::AcqRel, Ordering::Relaxed).is_ok()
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
            wholes,
            healing,
            ahead,
            awaited,
            watcher,
            info: Mutex::default(),
            shown,
            instance: gpu.instance.clone(),
            adapter: gpu.adapter.clone(),
            device: gpu.device.clone(),
            queue: gpu.queue.clone(),
            loupe: Mutex::default(),
            viewing,
            asking,
            frames,
        }
    }

    /// The full resolution let go, as another photo opens or the system runs short of memory: about 8 bytes a pixel.
    pub fn release(&self) {
        if let Ok(mut whole) = self.whole.lock() {
            *whole = None;
        }
    }

    /// Waits until every correction laid so far shows, or cannot.
    pub fn healed(&self) {
        self.healing.healed();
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
        if let Ok(mut last) = self.last.lock() {
            *last = Some(job.clone());
        }
        self.healing.ask(&job);
        // Asked under the viewer's lock, so the painter never reads the queue empty between this job and its mark.
        let mut busy = self.viewing.busy.lock().unwrap_or_else(PoisonError::into_inner);
        self.asked.put(job);
        busy.1 = true;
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
        self.ask(Job { viewport, stage, canvas, mat, coarse, edit: false, before, without, blend: look.compare as f32, split, ..job });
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

/// The half decode a view past the preview, a patch and a search for dust read, about 8 bytes a pixel: one photo's.
#[derive(Clone)]
pub(crate) struct Wholes {
    kept: Whole,
    /// Held while one is made, so two callers never decode the same photo.
    making: Arc<Mutex<()>>,
    engine: Shared,
}

impl Wholes {
    /// The photo at `path` as `reading` reads it, decoded unless it is kept; none, and none kept, once it is not `wanted`.
    pub fn of(&self, path: &str, reading: &Reading, wanted: impl Fn() -> bool) -> Result<Option<Source>, String> {
        let _making = self.making.lock().unwrap_or_else(PoisonError::into_inner);
        let kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner).as_ref().filter(|(p, r, _)| p == path && r == reading).map(|(.., s)| s.clone());
        if kept.is_some() || !wanted() {
            return Ok(kept);
        }
        // LibRaw's half size, the opening's own decode read back from the disk: the phone never demosaics a whole frame.
        let full = self.engine.full(render::decode_for(Path::new(path), reading.clone(), oni_decode::HALF)?)?;
        // Checked under the lock `release` takes, so a photo left while this one built is never kept.
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        if !wanted() {
            return Ok(None);
        }
        *kept = Some((path.to_string(), reading.clone(), full.clone()));
        Ok(Some(full))
    }
}

/// The full resolution a view reads past its preview, built one at a time; the last job is then asked again sharp, never
/// the job that began the build.
fn build_wholes(building: &Latest<Job>, wholes: &Wholes, asked: &Latest<Job>, canvas: &Mutex<Option<Canvas>>, last: &Mutex<Option<Job>>) {
    // A photo left, or a screen gone, wants no full resolution.
    let wanted =
        |path: &str| canvas.lock().unwrap_or_else(PoisonError::into_inner).is_some() && last.lock().is_ok_and(|l| l.as_ref().is_some_and(|j| *j.path == *path));
    loop {
        let Taken::Value(job) = building.take(None) else {
            continue;
        };
        if !matches!(wholes.of(&job.path, &Reading::of(&job.settings), || wanted(&job.path)), Ok(Some(_))) {
            continue;
        }
        // A finger still down asks again sharp when it lifts.
        let sharp = last.lock().ok().and_then(|l| l.clone()).filter(|j| !j.coarse);
        if let Some(job) = sharp.filter(|_| !asked.waiting()) {
            asked.put(job);
        }
    }
}

/// The photos of each list decoded into the disk cache in order, behind any decode the hand waits on; a newer list
/// replaces one under way.
fn read_ahead(ahead: &Arc<Latest<Vec<String>>>) {
    oni_engine::decode_gate::in_background();
    let newer = ahead.clone();
    oni_engine::decode_gate::only_while(move || !newer.waiting());
    while let Taken::Value(paths) = ahead.take(None) {
        for path in paths {
            if ahead.waiting() {
                break;
            }
            render::keep(Path::new(&path), &Reading::of(&crate::roll::kept(&path)));
        }
    }
}
