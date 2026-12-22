//! A frame rendered, encoded and laid: the render thread's own.

use super::*;

/// The open photo's full resolution, by its path and reading, once a view reads past its preview.
pub(super) type Whole = Arc<Mutex<Option<(String, Reading, Source)>>>;

/// What a frame did: it never reached the screen, or it was laid there, with where the photo now lies if that moved and
/// the surface's size if it is the first frame laid on it.
pub(super) enum Painted {
    Unseen,
    Laid(Option<Displayed>, Option<(u32, u32)>),
}

/// What `present` lays: the photo, a picture crossfaded over it by a share, 0 to 1, and the split's seam and return.
pub(super) struct Pictures<'a> {
    pub(super) photo: &'a wgpu::Texture,
    pub(super) over: Option<(&'a wgpu::Texture, f32)>,
    pub(super) split: Option<(f32, f32)>,
}

/// What the last frame encoded in the two target slots: its job, the after in slot 0 and the reference in slot 1 if
/// `over`, the full resolution it read, where it laid them, and the photo's size and whole place on the surface then.
pub(super) struct Encoded {
    pub(super) job: Job,
    pub(super) whole: bool,
    pub(super) over: bool,
    pub(super) laid: (f64, f64, f64, f64),
    pub(super) full: (f64, f64),
    pub(super) image: (f64, f64, f64, f64),
}

/// The most a hand's frame magnifies the pixels last rendered before it renders the view again.
const MAX_STRETCH: f64 = 1.5;

/// Where pictures laid at `laid`, the whole photo then lying at `was`, lie once it lies at `now`; none when that
/// stretches them past `MAX_STRETCH` either way or leaves bare a part of `shown` the photo covers.
pub(super) fn restretched(was: (f64, f64, f64, f64), laid: (f64, f64, f64, f64), now: (f64, f64, f64, f64), shown: (f64, f64, f64, f64)) -> Option<(f64, f64, f64, f64)> {
    let k = now.2 / was.2;
    if !(k.is_finite() && (1.0 / MAX_STRETCH..=MAX_STRETCH).contains(&k)) {
        return None;
    }
    let at = (now.0 + (laid.0 - was.0) * k, now.1 + (laid.1 - was.1) * k, laid.2 * k, laid.3 * k);
    let (x0, y0) = (shown.0.max(now.0), shown.1.max(now.1));
    let (x1, y1) = ((shown.0 + shown.2).min(now.0 + now.2), (shown.1 + shown.3).min(now.1 + now.3));
    let edge = 0.5;
    let covers = at.0 <= x0 + edge && at.1 <= y0 + edge && at.0 + at.2 >= x1 - edge && at.1 + at.3 >= y1 - edge;
    covers.then_some(at)
}

impl Job {
    /// Whether `other` lays the same pictures as this job, at most Compare's share and split differing.
    pub(super) fn renders_as(&self, other: &Job) -> bool {
        self.shows_as(other) && self.viewport == other.viewport && self.coarse == other.coarse && self.edit == other.edit
    }

    /// Whether `other` shows the same photo as this job, as edited, at most where the view lays it differing.
    fn shows_as(&self, other: &Job) -> bool {
        let Job { photo, path, settings, before, without, viewport: _, stage, canvas, mat, coarse: _, edit: _, blend: _, split: _, serial: _, edited: _ } = self;
        // The same edit is most often the same Arc, so a hand's frame compares no settings field by field.
        let same = |a: &Arc<PipelineSettings>, b: &Arc<PipelineSettings>| Arc::ptr_eq(a, b) || a == b;
        *photo == other.photo
            && *path == other.path
            && same(settings, &other.settings)
            && match (before, &other.before) {
                (Some(a), Some(b)) => same(a, b),
                (a, b) => a.is_none() && b.is_none(),
            }
            && *without == other.without
            && *stage == other.stage
            && *canvas == other.canvas
            && *mat == other.mat
    }
}

/// The render thread's own: the GPU, the engine, the kernels and what it keeps between frames.
pub(super) struct Painter {
    pub(super) device: wgpu::Device,
    pub(super) queue: wgpu::Queue,
    pub(super) engine: Shared,
    pub(super) negatives: Negatives,
    pub(super) display: display::Gpu,
    pub(super) blit: Option<Blit>,
    /// The photo's encoded picture and the one crossfaded over it, kept while their size holds, with the render each
    /// holds encoded, so a pan laying the same render again encodes nothing.
    pub(super) targets: [Option<((u32, u32), wgpu::Texture, u64)>; 2],
    pub(super) whole: Whole,
    /// The views that need the full resolution, read by the one thread that builds it.
    pub(super) building: Arc<Latest<Job>>,
    pub(super) canvas: Arc<Mutex<Option<Canvas>>>,
    pub(super) look: Arc<Mutex<Look>>,
    pub(super) asked: Arc<Latest<Job>>,
    pub(super) shown: Arc<AtomicU32>,
    /// The last acquire ran out of time: its job is asked again.
    pub(super) timed_out: bool,
    /// The last frame's submission, which the next job waits for, so the GPU never holds more than one frame's work.
    pub(super) in_flight: Option<wgpu::SubmissionIndex>,
    /// What the target slots hold, when the last frame encoded both pictures.
    pub(super) encoded: Option<Encoded>,
    /// The definition a hand's renders hold on this phone.
    pub(super) definition: crate::pace::Definition,
}

impl Painter {
    pub(super) fn whole(&self, path: &str, reading: &Reading) -> Option<Source> {
        self.whole.lock().ok()?.as_ref().filter(|(p, r, _)| p == path && r == reading).map(|(.., s)| s.clone())
    }

    /// The full resolution built behind the frame, by the one thread that builds it, the latest view replacing one not
    /// yet taken.
    fn build_whole(&self, job: &Job) {
        self.building.put(job.clone());
    }

    /// The job rendered and laid on the window; once it reached the screen, where it laid the photo if that moved.
    pub(super) fn paint(&mut self, job: &Job) -> Result<Painted, String> {
        if self.canvas.lock().unwrap_or_else(PoisonError::into_inner).is_none() {
            return Ok(Painted::Unseen);
        }
        let reading = Reading::of(&job.settings);
        let whole = self.whole(&job.path, &reading);
        // Compare's share or its split alone moved: the pictures last encoded are laid again, nothing rendered.
        let again = self.encoded.as_ref().filter(|e| e.over && e.job.renders_as(job) && e.whole == whole.is_some()).map(|e| e.laid);
        if let Some(laid) = again
            && let (Some((_, photo, _)), Some((_, over, _))) = (self.targets[0].clone(), self.targets[1].clone())
        {
            let pictures = Pictures { photo: &photo, over: Some((&over, job.blend)), split: job.split };
            return Ok(self.present(pictures, laid)?.map_or(Painted::Unseen, |first| Painted::Laid(None, first)));
        }
        // A hand moving the view lays the last pictures where the photo now lies while they still cover what it shows.
        let kept = self.encoded.as_ref().filter(|e| job.coarse && e.job.shows_as(job) && e.whole == whole.is_some());
        if let Some(&Encoded { over, laid, full, image, .. }) = kept {
            let framing = Framing { full, stage: job.stage, mat: job.mat };
            let drawn = framing.drawn(&job.viewport, job.canvas);
            let (x, y, w, h) = framing.image(&job.viewport);
            let now = (x + job.stage.at.0, y + job.stage.at.1, w, h);
            let shown = (drawn.at.0, drawn.at.1, drawn.size.0, drawn.size.1);
            let over = if over { self.targets[1].clone().map(|(_, o, _)| o) } else { None };
            if let (Some(laid), Some((_, photo, _))) = (restretched(image, laid, now, shown), self.targets[0].clone()) {
                let pictures = Pictures { photo: &photo, over: over.as_ref().map(|o| (o, job.blend)), split: job.split };
                let Some(first) = self.present(pictures, laid)? else {
                    return Ok(Painted::Unseen);
                };
                let moved = self.look.lock().ok().and_then(|mut look| look.photo.is_none_or(|open| open == job.photo).then(|| look.moved()).flatten());
                return Ok(Painted::Laid(moved, first));
            }
        }
        // A hand that keeps the scale renders sharp, so its region is the one its lift lays without a render.
        let held_scale = self.encoded.as_ref().is_some_and(|e| e.job.viewport.scale == job.viewport.scale);
        self.encoded = None;
        let negative = self.negatives.of(&self.engine, &job.path, reading.clone())?;
        let framing = Framing { full: negative.shown(&job.settings), stage: job.stage, mat: job.mat };
        let drawn = framing.drawn(&job.viewport, job.canvas);
        let view = render::View { viewport: framing.engine(&job.viewport, drawn), size: drawn.size, full: whole.clone(), coarse: (job.coarse && !held_scale) || job.edit, edit: job.edit };
        let began;
        let (after, before, placed) = {
            let mut engine = self.engine.lock()?;
            began = Instant::now();
            engine.hand_share = self.definition.share();
            let (after, placed) = engine.resident(&negative, &job.settings, Some(&view))?;
            let before = engine.before(&negative, job.before.as_deref(), Some(&view))?;
            (after, before, placed)
        };
        // The reference whole once it covers the photo, the photo alone while it lies under it; a split keeps both.
        let (photo, over) = match before {
            Some(before) if job.blend >= 1.0 && job.split.is_none() => (before, None),
            before => (after, before.filter(|_| job.blend > 0.0 || job.split.is_some())),
        };
        let photo = self.encoded(0, &photo)?;
        let over = over.map(|o| self.encoded(1, &o)).transpose()?;
        let (at, size) = (drawn.at, drawn.size);
        let laid = placed.map_or((at.0, at.1, size.0, size.1), |p| (at.0 + p.x, at.1 + p.y, p.width, p.height));
        if let Some(p) = &placed {
            let (x, y, w, h) = framing.image(&job.viewport);
            let image = (x + job.stage.at.0, y + job.stage.at.1, w, h);
            self.encoded = Some(Encoded { job: job.clone(), whole: whole.is_some(), over: over.is_some(), laid, full: p.full, image });
        }
        // Timed before the screen is asked for an image, which it may hold a whole refresh whatever the render took.
        if let Some(index) = self.in_flight.take_if(|_| view.coarse || view.edit) {
            let _ = oni_graph::ran(&self.device, &index);
            self.definition.ran(began.elapsed());
        }
        let pictures = Pictures { photo: &photo, over: over.as_ref().map(|o| (o, job.blend)), split: job.split };
        let Some(first) = self.present(pictures, laid)? else {
            return Ok(Painted::Unseen);
        };
        let Some(p) = placed else {
            return Ok(Painted::Laid(None, first));
        };
        let turn = Turn::of(&job.settings);
        // A frame of a photo left still painting tells nothing of the one opened since.
        let moved = self.look.lock().ok().and_then(|mut look| {
            if look.photo.is_some_and(|open| open != job.photo) {
                return None;
            }
            (look.full, look.turn) = (p.full, turn);
            look.moved()
        });
        let preview = f64::from(negative.size().0) / negative.full_width.max(1.0);
        let framing = Framing { full: p.full, ..framing };
        let scale = framing.scale(&job.viewport);
        // Asked as soon as a hand's view reads past the preview, so the full resolution is under way before it lifts.
        if whole.is_none() && viewport::enlarged(scale, preview, p.at_full_resolution) {
            self.build_whole(job);
        }
        Ok(Painted::Laid(moved, first))
    }

    /// `source` encoded for the screen in target `slot`, kept while its size holds.
    pub(super) fn encoded(&mut self, slot: usize, source: &Source) -> Result<wgpu::Texture, String> {
        let e = source.extent();
        let texture = match &self.targets[slot] {
            Some((_, t, id)) if *id == source.id() => return Ok(t.clone()),
            Some((size, t, _)) if *size == (e.w, e.h) => t.clone(),
            _ => display::Gpu::target(&self.device, e.w, e.h),
        };
        let picture = source.view().ok_or("a resident render is one texture")?;
        self.in_flight = Some(self.display.run(&self.device, &self.queue, picture, &Params::new(Screen::Srgb, e.w, e.h, 0), &texture));
        self.targets[slot] = Some(((e.w, e.h), texture.clone(), source.id()));
        Ok(texture)
    }

    /// `pictures` laid at `laid`, `x`, `y`, `w`, `h` in the surface's pixels from its top left, then shown; once shown,
    /// the surface's size if it is the first frame laid on it.
    fn present(&mut self, pictures: Pictures, laid: (f64, f64, f64, f64)) -> Result<Option<Option<(u32, u32)>>, String> {
        let mut held = self.canvas.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(c) = held.as_mut() else {
            return Ok(None);
        };
        if !c.configured {
            c.configure(&self.device)?;
        }
        // wgpu reports a pass it refuses to the device's handler alone, and presents the frame cleared to black.
        let drawn = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        if self.blit.as_ref().is_none_or(|b| b.format != c.config.format) {
            self.blit = Some(Blit::new(&self.device, c.config.format));
        }
        let blit = self.blit.as_mut().ok_or("no blit")?;
        // A surface outdated or lost is configured again once and asked again, as wgpu documents.
        let frame = match c.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                c.configure(&self.device)?;
                c.surface.get_current_texture()
            }
            other => other,
        };
        let frame = match frame {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            // The compositor holds every image while the app is away: wgpu says to skip the frame and ask again later.
            wgpu::CurrentSurfaceTexture::Timeout => {
                self.timed_out = true;
                return Ok(None);
            }
            wgpu::CurrentSurfaceTexture::Occluded => return Ok(None),
            other => return Err(format!("the screen's surface gave no frame: {other:?}")),
        };
        // Laid on the whole surface, which the view's region may not fill.
        let corners = corners(laid, (f64::from(c.config.width), f64::from(c.config.height)));
        let target = frame.texture.create_view(&Default::default());
        self.in_flight = Some(blit.draw(&self.device, &self.queue, &target, Laying { corners, srgb: c.srgb, pictures }));
        if let Some(refused) = pollster::block_on(drawn.pop()) {
            return Err(format!("the screen's surface was left undrawn: {refused}"));
        }
        self.queue.present(frame);
        self.shown.fetch_add(1, Ordering::Relaxed);
        Ok(Some(std::mem::take(&mut c.fresh).then_some((c.config.width, c.config.height))))
    }
}

/// A panic's own words, as `panic!` and the standard library's asserts lay them.
pub(super) fn said(payload: &(dyn std::any::Any + Send)) -> String {
    payload.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| payload.downcast_ref::<String>().cloned()).unwrap_or_else(|| "no words".into())
}
