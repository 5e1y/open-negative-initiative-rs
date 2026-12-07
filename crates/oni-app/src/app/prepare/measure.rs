//! The measure: off this thread with its progress and Stop, then landed as one gallery step.

use super::*;

/// The settings a frame of a negative's roll is read from, its RGB passes aside: on the roll's film, window and mask,
/// read through its stock's curve, as the base picked on it in the editor later is.
pub(in crate::app) fn measuring_start(
    before: &PipelineSettings,
    film: ConversionMode,
    window: Rect,
    mask: Option<&FlatField>,
    stops: f32,
    stock: Option<&str>,
) -> PipelineSettings {
    let mut start = roll::start(before, film, window, mask, stops);
    start.inverted_source = false;
    crate::app::organising::roll_card::dyed(&mut start, stock);
    start
}

impl Ctl {
    // MARK: - The measure

    /// `measureRoll`: every ticked frame read off this thread after the drafts' writes, the roll combined, every
    /// frame written onto it.
    pub(in crate::app) fn measure_roll(self: &Rc<Self>) {
        let film = self.state.borrow().prepare.film;
        match film {
            ConversionMode::Positive => return self.prepare_slides(),
            ConversionMode::Digital => return self.prepare_digital(),
            ConversionMode::Negative | ConversionMode::Monochrome => {}
        }
        let modes = self.automatic_modes();
        let (job, session) = {
            let mut s = self.state.borrow_mut();
            let open = s.open_path().map(str::to_string);
            let live = s.store.settings().clone();
            let r = &mut s.prepare;
            let picked: Vec<Frame> = r.frames.iter().filter(|f| f.ticked).cloned().collect();
            if picked.is_empty() || r.progress.is_some() {
                return;
            }
            r.stop.store(false, Ordering::Relaxed);
            r.progress = Some((0, picked.len()));
            let (window, mask, film, stop, session) = (r.window, r.mask(), r.film, r.stop.clone(), r.session);
            let stock = r.stock_or_default();
            let screen = s.screen;
            let aloft = s.org.after_disk.take_off();
            let job: Job = Box::new(move || {
                let paths: Vec<String> = picked.iter().map(|f| f.path.clone()).collect();
                let common = CaptureExposure::common(&paths.iter().map(|p| CaptureExposure::read(Path::new(p))).collect::<Vec<_>>());
                let stops = |path: &str| match (common, CaptureExposure::read(Path::new(path))) {
                    (Some(c), Some(own)) => own.stops() - c.stops(),
                    _ => 0.0,
                };
                let m = crate::measuring::measurer();
                // RGB passes: each band's magnification read once on the first frames, then each frame's shifts on its own preview.
                let triplets: Vec<(String, RgbPasses)> = picked.iter().filter_map(|f| rgb_passes::named_by(&f.path).map(|p| (f.path.clone(), p))).collect();
                let registrar = crate::passes::Registrar::new(&triplets);
                let mut jobs: Vec<roll::Job> = Vec::new();
                let mut frames = Vec::new();
                let side = oni_measure::tiles::roll_tile();
                let mut blank = Vec::new();
                let mut readings = autos::Readings::new();
                // What a frame is measured from: its sidecar, whether the measure may write it, and its start on the
                // roll's film, window, mask and passes.
                let measured_from = |path: &str| {
                    let (before, writable) = if Some(path) == open.as_deref() {
                        (live.clone(), true)
                    } else {
                        sidecar::read(Path::new(path), mosaic(path)).map(|l| (l.settings, l.writable)).unwrap_or_default()
                    };
                    let mut start = measuring_start(&before, film, window, mask.as_ref(), stops(path), stock.as_deref());
                    if let Some(passes) = rgb_passes::named_by(path) {
                        let passes = registrar.registered(path, passes);
                        rgb_passes::hold_one(path, passes.clone());
                        start.rgb_passes = Some(passes);
                    }
                    (before, writable, start)
                };
                for f in &picked {
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let (before, writable, start) = measured_from(&f.path);
                    if !writable {
                        continue;
                    }
                    let job = roll::Job { path: f.path.clone(), before, start };
                    // Every frame of the measure draws its tile on the measuring copy, uncropped.
                    let start = uncropped(&job.start);
                    let mut drawn = None;
                    let voted = frames.len();
                    if let Some((frame, tile, kept)) = m.and_then(|m| {
                        m.with(&f.path, &start, |r, copy| {
                            // Auto White Point's reading made now on the copy in hand, the frame's own framing, for the roll's end.
                            let kept = modes.white.then(|| oni_measure::lighting_kept::kept(r, copy, &job.start)).flatten();
                            Some((key::roll_measured(r, copy, &f.path, &start), oni_measure::tiles::tile(r, copy, &start, side), kept))
                        })
                    }) {
                        if let Some(kept) = kept {
                            readings.insert(f.path.clone(), kept);
                        }
                        // A frame holding nothing to place an end on, a blank one, rides on the roll without a vote.
                        match frame {
                            Some(frame) => frames.push(frame),
                            None => blank.push(f.path.clone()),
                        }
                        jobs.push(job);
                        if let Some(tile) = tile {
                            drawn = trace::Drawn::of(&tile, screen).zip(negative::of(&tile));
                        }
                    }
                    // The roll as it would combine now, sent once per frame that voted.
                    let roll = (frames.len() > voted).then(|| roll::combined(&frames, film, None)).flatten().map(|r| (trace::Drawn::roll(&frames, &r, film), frames.len()));
                    let landed = trace::Landed { name: oni_library::paths::name(&f.path), frame: drawn, roll };
                    with_shell(move |c| c.measure_progressed(session, landed));
                }
                let stopped = stop.load(Ordering::Relaxed);
                // The bare film is picked in the editor, on the roll measured: until then its colour waits on it.
                let channels = jobs.first().is_some_and(|j| j.start.camera_channels);
                let awaiting = |r| oni_settings::frame::RollReference { awaiting_base: true, camera_channels: channels, ..r };
                let reference = if stopped { None } else { roll::combined(&frames, film, None).map(awaiting) };
                let mut written: Option<Written> =
                    reference.map(|reference| jobs.iter().map(|j| (j.path.clone(), j.before.clone(), oni_core::balance::written(&reference, &j.start))).collect());
                // The white stands on the window's white, there without the base; the balance waits on the base's pick.
                if let Some(written) = written.as_mut() {
                    autos::laid_on(written, oni_core::auto::Modes { balance: None, ..modes }, &readings, &stop, session);
                }
                let stopped = stop.load(Ordering::Relaxed);
                let written = written.filter(|_| !stopped);
                with_shell(move |c| c.land_measure(aloft, session, written, stopped, &paths, &blank));
            });
            (job, session)
        };
        let _ = session;
        self.state.borrow().prepare.post(job);
        self.trace_cleared();
        self.publish_prepare();
        self.publish_bar();
    }

    /// A frame read: the count moves on, and what it drew is morphed into.
    pub(in crate::app) fn measure_progressed(self: &Rc<Self>, session: u64, landed: trace::Landed) {
        {
            let r = &mut self.state.borrow_mut().prepare;
            if r.session != session {
                return;
            }
            if let Some(p) = r.progress.as_mut() {
                p.0 += 1;
            }
        }
        self.trace_landed(landed);
        self.publish_prepare();
    }

    /// The measure's progress and previews ended for `session`, the roll's frames by path; `None` for a
    /// session gone, whose landing changes nothing.
    pub(super) fn prepare_ended(&self, session: u64) -> Option<Vec<String>> {
        let prepared = {
            let mut s = self.state.borrow_mut();
            let r = &mut s.prepare;
            if r.session != session {
                return None;
            }
            r.progress = None;
            r.writing = false;
            r.laying = None;
            r.session += 1;
            r.tiles.clear();
            r.card = None;
            if let Some(p) = &r.previews {
                p.reset(r.session);
            }
            r.frames.iter().map(|f| f.path.clone()).collect()
        };
        self.trace_cleared();
        Some(prepared)
    }

    /// The editor leaves the frame the measure landed on alone: the status bar's word on the whole roll goes.
    pub(in crate::app) fn leave_landed(&self) {
        if std::mem::take(&mut self.state.borrow_mut().prepare.landed_alone) {
            self.publish_landed();
        }
    }

    pub(super) fn publish_landed(&self) {
        if let Some(w) = self.window() {
            w.global::<Preparing>().set_landed_alone(self.state.borrow().prepare.landed_alone);
        }
    }

    /// The open frame on disk before a draft is written or dropped: the write reads its settings back,
    /// and must not revive older ones.
    fn flush_open(&self) {
        if let Some(failure) = self.state.borrow_mut().store.flush() {
            crate::timing::line(&format!("the open frame's settings could not be saved: {failure}"));
        }
    }

    /// `saveRollDraft`: each folder's draft written or removed on the serial thread, after the writes
    /// before it, one file a folder whatever its frames.
    pub(in crate::app) fn save_draft(&self) {
        self.flush_open();
        let job = {
            let r = &mut self.state.borrow_mut().prepare;
            let Some(drafts) = r.step_drafts() else { return };
            let flight = drafts_flight(&drafts);
            let job: Job = Box::new(move || {
                let refused = draft::written(drafts);
                drop(flight);
                if let Some(cause) = refused.first().cloned() {
                    let n = refused.len() as u64;
                    with_shell(move |c| c.told(tr("Prepare the Roll"), &trn("One frame's preparation could not be saved: {cause}", "{n} frames' preparation could not be saved: {cause}", n).replace("{cause}", &cause)));
                }
            });
            job
        };
        self.state.borrow().prepare.post(job);
    }

    /// A roll left unmeasured keeps nothing: so the roll opens again on its first step.
    pub(in crate::app) fn discard_draft(&self) {
        self.flush_open();
        self.state.borrow_mut().prepare.draft_id = None;
        self.drop_drafts();
    }

    /// The roll's frames taken out of their folders' drafts on the serial thread, after the writes before it.
    pub(super) fn drop_drafts(&self) {
        let drafts = self.state.borrow().prepare.dropped();
        let flight = drafts_flight(&drafts);
        self.state.borrow().prepare.post(Box::new(move || {
            let _ = draft::written(drafts);
            drop(flight);
        }));
    }

    /// As the window closes: the step's draft handed to its thread, which a close waits for as for any gesture on the
    /// disk; none behind a measure, which lands on this thread.
    pub(in crate::app) fn flush_drafts(&self) {
        self.keep_picker();
        if self.state.borrow().prepare.progress.is_some() {
            return;
        }
        self.save_draft();
    }

    /// The draft writes queued so far, waited for where a gesture's run calls it, off this thread: a move of their
    /// frames' folder goes after them, where a later write finds no photo. None behind a measure.
    pub(in crate::app) fn drafts_drained(&self) -> impl FnOnce() + Send + 'static {
        let (done, waited) = mpsc::channel::<()>();
        if self.state.borrow().prepare.progress.is_none() {
            self.state.borrow().prepare.post(Box::new(move || {
                let _ = done.send(());
            }));
        }
        move || {
            let _ = waited.recv();
        }
    }
}

/// The drafts' writes counted as a gesture in flight until their job ends, a close naming their folders should their
/// disk stop answering.
fn drafts_flight(drafts: &Drafts) -> crate::app::gestures::Flight {
    crate::app::gestures::Flight::new(tr("Prepare the Roll"), drafts.iter().map(|part| part.folder.clone()).collect())
}
