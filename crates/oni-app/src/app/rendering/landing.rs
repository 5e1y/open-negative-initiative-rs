//! A render landing: stale ones dropped, the rest encoded into the canvas where the viewport lays it.

use super::*;

/// Renders the render thread drew, waiting for the interface thread: the event posted with each takes them, or the
/// start of the next frame drawn, whichever comes first.
static LANDED: std::sync::Mutex<Vec<Delivery>> = std::sync::Mutex::new(Vec::new());

/// A render drawn, from the render thread: kept for the interface thread and an event posted for it.
pub(in crate::app) fn landed(delivery: Delivery) {
    LANDED.lock().unwrap_or_else(|e| e.into_inner()).push(delivery);
    with_shell(|c| c.deliver_landed());
}

/// Renders drawn and not laid yet, which the checks read.
pub fn renders_waiting() -> usize {
    LANDED.lock().unwrap_or_else(|e| e.into_inner()).len()
}

/// The start of a frame the window draws, its drawable acquired: renders drawn while the interface thread waited for it
/// are laid first, so this frame shows them rather than the next (a frame's acquire blocks up to one refresh on macOS).
pub fn before_frame() {
    if let Some(c) = SHELL.with(|s| s.borrow().upgrade()) {
        c.deliver_landed();
    }
}

impl Ctl {
    /// Every render the render thread drew and the interface thread has not laid yet, in the order drawn.
    pub fn deliver_landed(self: &Rc<Self>) {
        let waiting = std::mem::take(&mut *LANDED.lock().unwrap_or_else(|e| e.into_inner()));
        for delivery in waiting {
            self.deliver(delivery);
        }
    }

    /// A render arrived: stale ones are dropped, the rest encoded into the canvas.
    pub(in crate::app) fn deliver(self: &Rc<Self>, delivery: Delivery) {
        let delivered = Instant::now();
        let done = match delivery {
            // Frames edited together own the canvas; the open one's render waits for the group to end.
            Delivery::Render(_) if self.together_shown() => return,
            Delivery::Render(done) => done,
            Delivery::Inputs { path, inputs } => return self.inputs_landed(&path, inputs),
            Delivery::Counted { .. } if self.together_shown() => return,
            Delivery::Counted { path, picture } => return self.counted_landed(&path, picture),
        };
        let Some(w) = self.window() else { return };
        let done = match done {
            Ok(d) => d,
            Err((path, e)) => {
                match self.state.borrow_mut().frame_for(&path.to_string_lossy()) {
                    Some(f) => f.failed = true,
                    None => return,
                }
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                return self.canvas_failed(tr!("{name}: could not be rendered", name = name), false, &e);
            }
        };
        {
            let mut s = self.state.borrow_mut();
            if s.frame_for(&done.path.to_string_lossy()).is_none_or(|f| done.revision < f.requests.rendered) {
                return;
            }
        }
        // A render of the open frame that landed is the truth about it: no failure stands over it.
        w.global::<Canvas>().set_failure("".into());
        w.global::<Canvas>().set_convertible(false);
        let frame = crate::anonymity::token(&done.path.to_string_lossy());
        let shown = Shown { kind: done.kind, asked: done.asked, pipeline: done.pipeline, drawn: done.drawn, delivered, frame };
        let e = done.picture.extent();
        let (width, height) = (e.w as usize, e.h as usize);
        // The hand may have moved the view since the job was asked: the render goes where it now lies.
        let now = self.canvas_size().map(|size| (self.state.borrow().viewport, size));
        let laid = |p: Option<Placed>| match (p, done.view, now) {
            (Some(p), Some(job), Some(now)) => Some(super::resizing::moved(p, job, now)),
            (p, _, _) => p,
        };
        self.lay(laid(done.placed), (width, height));
        self.land_before(done.before);
        {
            let mut s = self.state.borrow_mut();
            if let Some(f) = s.frame.as_mut() {
                f.requests.rendered = done.revision.max(1);
            }
            s.renders += 1;
        }
        let scales = done.view.zip(now).zip(done.placed).map(|((job, now), p)| (job.0.effective_scale(p.full, job.1), now.0.effective_scale(p.full, now.1)));
        self.encode(done.picture, shown, None);
        self.lay_zones(done.zones);
        if let Some((asked_scale, landed_scale)) = scales {
            let stages = crate::bench::chain::Stages { asked: done.asked, started: done.drawn - done.pipeline, drawn: done.drawn, delivered, encoded: Instant::now() };
            crate::bench::chain::viewed(crate::bench::chain::Viewed { stages, coarse: done.coarse, asked_scale, landed_scale });
        }
        w.window().request_redraw();
        let size = self.shown_size().unwrap_or((width as f64, height as f64));
        self.lay_frame_line(size);
    }

    fn lay_frame_line(&self, size: (f64, f64)) {
        let line = self.frame_line(size);
        if let Some(w) = self.window() {
            w.global::<Canvas>().set_status(line.as_str().into());
        }
        self.state.borrow_mut().frame_line = line;
    }

    /// The open photo's name, its place on the roll, which a name alone loses on a long one, and its size.
    fn frame_line(&self, (width, height): (f64, f64)) -> String {
        let s = self.state.borrow();
        let path = s.open_path();
        let place = path.and_then(|p| s.archive.as_ref()?.place(p));
        let place = place.map(|(number, count)| format!(" · {}", tr!("Frame {number} of {count}", number = number, count = count)));
        format!("{}{} · {width:.0} × {height:.0}", path.map(stem).unwrap_or_default(), place.unwrap_or_default())
    }

    /// The roll gained or lost photos: the photo on screen says its place anew, never over another message.
    pub(in crate::app) fn publish_place(&self) {
        let Some(w) = self.window() else { return };
        let shown = {
            let s = self.state.borrow();
            !s.frame_line.is_empty() && w.global::<Canvas>().get_status() == s.frame_line.as_str()
        };
        if let Some(size) = self.shown_size().filter(|_| shown) {
            self.lay_frame_line(size);
        }
    }

    /// The size the status line says: the photo's kept size, the crop's own figure, but the whole scan's where a tool
    /// shows it, Crop's own framing aside; never a render's reduced extent scaled back up.
    fn shown_size(&self) -> Option<(f64, f64)> {
        let whole = self.state.borrow().placed().and_then(|p| p.geometry.filter(|g| g.crop_bypassed).map(|_| p.full));
        whole.filter(|_| !self.cropping()).or_else(|| self.kept_size())
    }

    /// The open frame's decode failed under the reading it still wants: the card says why, and offers
    /// the conversion when the file is a Nikon HE RAW.
    pub(in crate::app) fn decode_failed(self: &Rc<Self>, path: &str, e: String) {
        if let Some(f) = self.state.borrow_mut().frame_for(path) {
            f.failed = true;
        }
        let name = Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let failure = if e == crate::render::cut_short() { tr!("{name}: cut short", name = name) } else { tr!("{name}: could not be decoded", name = name) };
        let convertible = crate::adobe_dng::is_nikon_he(Path::new(path));
        self.canvas_failed(failure, convertible, &format!("{}: {e}", stem(path)));
    }

    /// The canvas emptied under a failure card, as it never keeps another picture under this frame's name.
    fn canvas_failed(&self, failure: String, convertible: bool, said: &str) {
        let Some(w) = self.window() else { return };
        self.blank_canvas();
        self.lay_zones(None);
        w.global::<Canvas>().set_failure(failure.into());
        w.global::<Canvas>().set_convertible(convertible);
        self.clear_output();
        self.say(&tr!("Not rendered: {e}", e = said));
    }

    /// The output histogram emptied, for a frame with no render to count.
    pub(in crate::app) fn clear_output(&self) {
        if let Some(w) = self.window() {
            super::plots::clear(&w, super::plots::Slot::Output);
        }
        self.state.borrow_mut().histogram_dirty = false;
    }

    /// The histogram's picture of the open frame, counted at the image's cadence; another photo's is dropped.
    fn counted_landed(&self, path: &Path, picture: oni_graph::Source) {
        {
            let mut guard = self.state.borrow_mut();
            if guard.frame_for(&path.to_string_lossy()).is_none() {
                return;
            }
            let s = &mut *guard;
            let Some(f) = s.frame.as_mut() else { return };
            if f.requests.count.take(picture, false) {
                s.gpu.count_due(&mut f.requests.count);
            }
        }
        self.watch_histogram();
    }

    /// The input distributions of a render already shown, a plot off screen keeping its last; another
    /// photo's are dropped.
    fn inputs_landed(&self, path: &Path, inputs: InputHistograms) {
        {
            let mut s = self.state.borrow_mut();
            let Some(f) = s.frame_for(&path.to_string_lossy()) else { return };
            let last = f.requests.inputs.clone().unwrap_or_default();
            let inputs = InputHistograms { levels: inputs.levels.or(last.levels), curves: inputs.curves.or(last.curves) };
            if f.requests.inputs.as_ref() == Some(&inputs) {
                return;
            }
            f.requests.inputs = Some(inputs);
            f.requests.inputs_drawn = None;
        }
        self.publish_inputs();
    }

    /// Lays the render where the viewport puts it; a picture with no place (a thumbnail waiting for its
    /// render) where the viewport will put the photo, its size guessed from the last photo's.
    pub(in crate::app) fn lay(&self, placed: Option<Placed>, size: (usize, usize)) {
        let Some(w) = self.window() else { return };
        let scale = f64::from(w.window().scale_factor());
        let rect = match (placed, self.canvas_size()) {
            (Some(p), _) => (p.x, p.y, p.width, p.height),
            (None, Some(view)) => {
                let s = self.state.borrow();
                s.viewport.placement(super::placeholder::guessed_full((size.0 as f64, size.1 as f64), s.full_size()), view).image
            }
            (None, None) => return,
        };
        resizing::laid_in(self.canvas_size());
        let c = w.global::<Canvas>();
        if let Some(view) = self.canvas_size() {
            let s = self.state.borrow();
            let full = placed.map_or_else(|| super::placeholder::guessed_full((size.0 as f64, size.1 as f64), s.full_size()), |p| p.full);
            let image = s.viewport.placement(full, view).image;
            let [x, y, width, height] = [image.0, image.1, image.2, image.3].map(|v| (v / scale) as f32);
            c.set_image_x(x);
            c.set_image_y(y);
            c.set_image_width(width);
            c.set_image_height(height);
        }
        // A render landing where the last one lay, as every notch's does, moves nothing to publish.
        let at = [rect.0, rect.1, rect.2, rect.3].map(|v| (v / scale) as f32);
        let unmoved = placed.is_some() && self.state.borrow().placed() == placed && at == [c.get_frame_x(), c.get_frame_y(), c.get_frame_width(), c.get_frame_height()];
        if unmoved {
            return;
        }
        {
            let mut s = self.state.borrow_mut();
            if let Some(p) = placed {
                s.full_size = Some(p.full);
            }
            if let Some(f) = s.frame.as_mut() {
                f.placed = placed;
            }
        }
        crate::hz::changed();
        c.set_frame_x(at[0]);
        c.set_frame_y(at[1]);
        c.set_frame_width(at[2]);
        c.set_frame_height(at[3]);
        self.note_canvas(None);
        let bubble = {
            let s = self.state.borrow();
            match (placed, self.canvas_size()) {
                (Some(p), Some(size)) => {
                    let current = s.viewport.effective_scale(p.full, size);
                    let ratio = s.negative().filter(|n| n.full_width > 0.0).map_or(1.0, |n| f64::from(n.size().0) / n.full_width);
                    let enlarged = viewport::enlarged(current, ratio, p.at_full_resolution);
                    Some((viewport::zoom_label(current), enlarged, s.viewport.rung(-1, p.full, size).is_some(), s.viewport.rung(1, p.full, size).is_some()))
                }
                _ => None,
            }
        };
        let (label, enlarged, out, inward) = bubble.unwrap_or_default();
        // A wheel, a pinch or a double click moves the view outside any menu item: ⌘− and ⌘+ follow it.
        let reach = (c.get_can_zoom_out(), c.get_can_zoom_in()) != (out, inward);
        c.set_zoom_label(label.into());
        c.set_enlarged(enlarged);
        c.set_can_zoom_out(out);
        c.set_can_zoom_in(inward);
        self.publish_framing();
        self.publish_dedust();
        if reach {
            self.publish_menus();
        }
    }

    /// The display kernel writes the canvas texture, which the next frame draws, or which is read back
    /// on a window that cannot take it.
    pub(in crate::app) fn encode(&self, picture: oni_graph::Source, shown: Shown, counted: Option<oni_graph::Source>) {
        let Some(w) = self.window() else { return };
        let canvas = self.canvas_size();
        let mut refused: Option<String> = None;
        let image = {
            let mut guard = self.state.borrow_mut();
            let s = &mut *guard;
            let screen = s.screen;
            let g = &mut s.gpu;
            let e = picture.extent();
            let (source, wd, ht) = (picture.view().expect("a resident render is one texture").clone(), e.w, e.h);
            // The texture is imported once per step of size, the render written in its corner and shown
            // clipped, so a pan or a pinch rewrites texels only. One Slint refuses is not kept, so the next
            // render tries again rather than drawing nowhere.
            let (bw, bh) = stepped((wd, ht));
            g.seed = g.seed.wrapping_add(1);
            let seed = g.seed;
            let k = grounded(s, zebra(s, Params::new(screen, wd, ht, seed), s.placed(), wd, canvas));
            let g = &mut s.gpu;
            let made = g.target.as_ref().is_none_or(|t| (t.width(), t.height()) != (bw, bh));
            let (target, encoded) = g.encode(g.target.as_ref(), (bw, bh), &source, &k, (wd, ht));
            let imported = match encoded {
                Ok(image) => {
                    g.target = Some(target);
                    image
                }
                Err(e) => {
                    refused = Some(e);
                    None
                }
            };
            g.current = Some(picture);
            // The histogram describes the whole picture at one size, never the zoom's part of it.
            if let Some(f) = s.frame.as_mut() {
                if let Some(picture) = counted {
                    f.requests.count.take(picture, true);
                }
                s.gpu.count_due(&mut f.requests.count);
            }
            (imported, shown, (wd, ht), made)
        };
        self.watch_histogram();
        let c = w.global::<Canvas>();
        if let (Some(image), ..) = &image {
            let open = self.state.borrow().open_path().map(str::to_string);
            if let Some(path) = open {
                self.walk_now(&path);
            }
            c.set_frame(image.clone());
            self.stand_in_landed();
        }
        c.set_frame_clip_width(image.2.0 as i32);
        c.set_frame_clip_height(image.2.1 as i32);
        c.set_frame_revision(c.get_frame_revision().wrapping_add(1));
        self.note_canvas(image.3.then_some(crate::bench::chain::Side::After));
        crate::hz::changed();
        crate::travels::landed();
        if let Some(e) = refused {
            timing::line(&format!("the canvas cannot take the render's texture: {e}"));
            static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if !SAID.swap(true, std::sync::atomic::Ordering::Relaxed) {
                self.say(tr("The picture cannot be shown on this graphics card; the log names why."));
            }
        }
        self.shown(image.1);
    }

    /// A render reached the screen: its line, and a notch's place in the centiles.
    pub(in crate::app) fn shown(&self, shown: Shown) {
        let end_to_end = shown.asked.elapsed();
        timing::render(shown.kind, &shown.frame, shown.pipeline, end_to_end);
        if shown.kind == Kind::View {
            self.state.borrow_mut().views.record(end_to_end, Instant::now());
        }
        if shown.kind == Kind::Notch {
            let encoded = Instant::now();
            let started = shown.drawn.checked_sub(shown.pipeline).unwrap_or(shown.drawn);
            crate::bench::chain::notch(crate::bench::chain::Stages { asked: shown.asked, started, drawn: shown.drawn, delivered: shown.delivered, encoded });
            let report = {
                let mut s = self.state.borrow_mut();
                s.notches.record(end_to_end, encoded);
                s.notches.due()
            };
            if let Some(report) = report {
                timing::line(&report);
            }
        }
    }
}

/// The display texture holding a render of `size`, rounded up to `TARGET_STEP`.
pub(super) fn stepped((w, h): (u32, u32)) -> (u32, u32) {
    (w.div_ceil(TARGET_STEP) * TARGET_STEP, h.div_ceil(TARGET_STEP) * TARGET_STEP)
}

/// The display texture grows and shrinks by this many pixels a side, so a pan or a pinch keeps it.
const TARGET_STEP: u32 = 256;
