//! Entering Prepare the Roll from its three keys, and leaving it.

use super::*;
use crate::app::Pending;

impl Ctl {
    // MARK: - Entering and leaving

    /// PREPARE ROLL, from the bar, the menu, the gallery's column or the editor's Roll tab: the selection's roll, one
    /// frame bringing its folder's own, loaded as the gallery's sidebar holds it, then gone on from its film step.
    pub(in crate::app) fn prepare_roll(self: &Rc<Self>) {
        let targets = self.roll_targets();
        let back = self.window().is_some_and(|w| w.global::<App>().get_gallery());
        self.roll_of(targets, move |c, paths, left| c.go_on_roll(&paths, left, back));
    }

    /// The gallery's sidebar on a roll never prepared: its film step loaded on the selection, no step on screen; a single
    /// photo picked of a camera's roll is the one Use This Frame as Flat-Field takes.
    pub(in crate::app) fn stage_roll(self: &Rc<Self>) {
        let (targets, single) = {
            let s = self.state.borrow();
            if s.prepare.shown || s.prepare.progress.is_some() {
                return;
            }
            let targets = s.roll_targets(true);
            let single = (s.picks.selection.len() == 1).then(|| s.picks.selection.iter().next().cloned()).flatten();
            (targets, single)
        };
        self.roll_of(targets, move |c, paths, left| {
            c.load_roll(&paths, left);
            {
                let r = &mut c.state.borrow_mut().prepare;
                r.flat_pick = single.filter(|p| r.frames.iter().any(|f| &f.path == p));
            }
            c.publish_prepare();
        });
    }

    /// The gallery's sidebar off a roll never prepared: the roll loaded for it let go, unless it is going on to its window.
    pub(in crate::app) fn unstage_roll(&self) {
        let staged = {
            let r = &mut self.state.borrow_mut().prepare;
            let staged = r.staged && r.progress.is_none() && !r.going_on;
            if staged {
                r.staged = false;
                r.session += 1;
                r.going_on = false;
            }
            staged
        };
        if staged {
            self.publish_prepare();
        }
    }

    /// The roll on `paths` gone on from its film step, once its first frame is read; Cancel then returns to the
    /// gallery when `back` says so.
    pub(in crate::app) fn go_on_roll(self: &Rc<Self>, paths: &[String], left: usize, back: bool) {
        if !self.load_roll(paths, left) {
            return;
        }
        {
            let r = &mut self.state.borrow_mut().prepare;
            r.going_on = true;
            r.back_to_gallery = back;
        }
        self.go_on();
    }

    /// The film step gone on: a digital roll prepared at once, any other's window on screen; held until the roll's
    /// first frame, which names its film, is read.
    pub(super) fn go_on(self: &Rc<Self>) {
        let film = {
            let r = &mut self.state.borrow_mut().prepare;
            let read = r.sources.first().is_some_and(|f| r.read.contains_key(&f.path));
            if !r.going_on || !read || r.shown {
                return;
            }
            r.going_on = false;
            r.film
        };
        if film == ConversionMode::Digital {
            return self.measure_roll();
        }
        self.show_window();
    }

    /// The window step on screen, the roll's previews asked for its card.
    fn show_window(self: &Rc<Self>) {
        let Some(w) = self.window() else { return };
        let paths = {
            let mut s = self.state.borrow_mut();
            s.shelf.hovered = None;
            let r = &mut s.prepare;
            r.step = Step::Window;
            r.staged = false;
            r.at = 0;
            r.tutorial_hidden = false;
            r.set_shown(true);
            r.refresh_previews();
            r.frame_paths()
        };
        self.flight_left();
        self.dng_roll_entered(&paths);
        self.save_draft();
        self.publish_menus();
        self.publish_bar();
        self.publish_prepare();
        w.invoke_refocus();
    }

    /// Back to the film step: the gallery's sidebar again, the roll as it stands, its choices kept.
    pub(in crate::app) fn back_to_film(self: &Rc<Self>) {
        {
            let r = &mut self.state.borrow_mut().prepare;
            if !r.shown || r.progress.is_some() {
                return;
            }
            r.step = Step::Film;
            r.set_shown(false);
            r.staged = true;
        }
        if let Some(w) = self.window() {
            w.global::<App>().set_gallery(true);
        }
        self.save_draft();
        self.publish_prepare();
        self.publish_tiles();
        self.publish_menus();
        self.publish_bar();
        self.request_render();
    }

    /// `roll(of:)`: the frame's gallery group read off this thread, kept to its own roll; a project's
    /// band, which lays every roll in one run, gives the photos of the frame's folder alone.
    pub(in crate::app) fn roll_of(self: &Rc<Self>, targets: Vec<String>, then: impl FnOnce(&Rc<Ctl>, Vec<String>, usize) + Send + 'static) {
        let folder: Option<Vec<String>> = {
            let s = self.state.borrow();
            match targets.as_slice() {
                [picked] => s.org.bands.iter().find(|b| b.entries.iter().any(|e| &e.path == picked)).map(|b| {
                    let roll = oni_library::paths::parent(picked);
                    let kept = |e: &&oni_library::Entry| !s.org.projects_surface || oni_library::paths::parent(&e.path) == roll;
                    b.entries.iter().filter(kept).map(|e| e.path.clone()).collect()
                }),
                _ => None,
            }
        };
        std::thread::spawn(move || {
            let (paths, left) = match folder {
                Some(folder) => {
                    let own = own_roll(&targets[0], &folder, roll_membership::reference);
                    let left = folder.len() - own.len();
                    (own, left)
                }
                None => (targets, 0),
            };
            with_shell(move |c| then(c, paths, left));
        });
    }

    /// `enterRollReference`: every frame ticked, the film step, then each sidecar read off this thread; whether the
    /// roll on `paths` is the one loaded, the one loaded already kept as it stands.
    pub(in crate::app) fn load_roll(self: &Rc<Self>, paths: &[String], left_out: usize) -> bool {
        // A roll asked for before the export or a sheet stood lands under neither.
        if self.covered() {
            return false;
        }
        let wanted: HashSet<&String> = paths.iter().collect();
        let session = {
            let mut s = self.state.borrow_mut();
            let ordered: Vec<(String, String)> = s.rows().iter().filter(|e| wanted.contains(&e.path)).map(|e| (e.path.clone(), e.fingerprint.clone())).collect();
            if ordered.is_empty() || s.prepare.progress.is_some() {
                return false;
            }
            let same = ordered.len() == s.prepare.sources.len() && s.prepare.sources.iter().all(|f| ordered.iter().any(|(p, _)| *p == f.path));
            if s.prepare.loaded() && same {
                return true;
            }
            if s.prepare.shown {
                return false;
            }
            let r = &mut s.prepare;
            r.frames = ordered.iter().map(|(p, f)| Frame::new(p, f)).collect();
            r.sources = r.frames.clone();
            (r.pass_offset, r.grouping) = (0, None);
            r.pass_pictures.clear();
            rgb_passes::release();
            r.left_out = left_out;
            r.read.clear();
            r.step = Step::Film;
            r.at = 0;
            r.flat_pick = None;
            r.session += 1;
            r.tiles.clear();
            r.card = None;
            r.shown_path = None;
            r.stop.store(false, Ordering::Relaxed);
            r.laid_window = r.window;
            r.draft_id = None;
            r.draftless.clear();
            r.draft_waiting = false;
            r.going_on = false;
            r.staged = true;
            if let Some(p) = &r.previews {
                p.reset(r.session);
            }
            r.session
        };
        let reading = paths.to_vec();
        std::thread::spawn(move || {
            let captures: Vec<Option<CaptureExposure>> = reading.iter().map(|p| CaptureExposure::read(Path::new(p))).collect();
            with_shell(move |c| {
                {
                    let mut s = c.state.borrow_mut();
                    if s.prepare.session != session {
                        return;
                    }
                    // On the sources too, which a regrouping lays the frames from.
                    let r = &mut s.prepare;
                    for (path, capture) in reading.iter().zip(captures) {
                        for f in r.sources.iter_mut().chain(r.frames.iter_mut()).filter(|f| &f.path == path) {
                            f.capture = capture;
                        }
                    }
                }
                c.publish_prepare();
            });
        });
        // The folders' drafts read first, as a draft is the roll's choice; then framings land frame by frame,
        // none waiting for a slower scan. On the drafts' thread, so a roll just left is read once its drafts go.
        let paths = paths.to_vec();
        self.state.borrow().prepare.post(Box::new(move || {
            let loaded: Vec<Option<sidecar::Loaded>> = paths.iter().map(|p| sidecar::read(Path::new(p), mosaic(p)).ok()).collect();
            let found = draft::found(&paths);
            for (index, ((path, loaded), found)) in paths.into_iter().zip(loaded).zip(found).enumerate() {
                let read = loaded.map(|l| l.settings).unwrap_or_default();
                let aspect = aspect(scan_size(&path), &read.geometry);
                with_shell(move |c| c.land_frame(session, &path, read, found, index == 0, aspect));
            }
        }));
        self.publish_prepare();
        true
    }

    /// `landRollFrame`: the frame's framing, its preview asked, the roll's values off the first.
    pub(in crate::app) fn land_frame(self: &Rc<Self>, session: u64, path: &str, read: PipelineSettings, draft: Option<oni_settings::prepare::Draft>, first: bool, aspect: Option<f64>) {
        // Only the first frame and a draft group the roll's files.
        let known = if first || draft.is_some() { self.known() } else { passes::Known::new() };
        // The roll's stock as its folder's marker names it, else as the first frame's sidecar does.
        let stock = if first { self.state.borrow().roll_stock_at(path).or(read.film.as_ref().and_then(|f| f.stock.clone())) } else { None };
        let (waited, grouped) = {
            let kept = self.remembered_flat_field();
            let mut s = self.state.borrow_mut();
            let r = &mut s.prepare;
            if !r.loaded() || r.session != session {
                return;
            }
            r.read.insert(path.to_string(), read.clone());
            // Prepare the Roll shows and measures each scan whole, whatever its crop (owner's call).
            let whole = uncropped(&read);
            if let Some(source) = r.sources.iter_mut().find(|f| f.path == path) {
                source.crop = whole.geometry.crop;
                source.aspect = aspect;
                if read.rgb_passes.is_some() {
                    source.passes = read.rgb_passes.clone();
                }
            }
            if let Some(f) = r.frames.iter_mut().find(|f| f.path == path) {
                if read.rgb_passes.is_some() && f.passes.is_none() {
                    f.passes = read.rgb_passes.clone();
                }
                f.crop = whole.geometry.crop;
                f.aspect = aspect;
                if let Some(p) = r.previews.as_ref().filter(|_| r.shown) {
                    p.add(path, &whole);
                }
            }
            if first {
                if let Some(a) = aspect {
                    r.aspect = a;
                }
                r.window = read.geometry.measure_window.unwrap_or_else(|| oni_settings::geometry::proposal(read.geometry.crop, false));
                r.laid_window = r.window;
                r.flat = crate::flat_fields::with_remembered(&read.flat_field, kept);
                // A slide once read as its own negative comes back as the positive it is.
                r.film = if read.inverted_source { ConversionMode::Positive } else { read.mode };
                r.stock = stock.clone();
                let capture = if read.rgb_passes.is_some() {
                    Capture::RgbPasses
                } else if read.decoded_from_mosaic {
                    Capture::Camera
                } else {
                    Capture::Scanner
                };
                r.group_as(capture, r.pass_order, r.pass_offset, &known);
            }
            let resumed = r.resume(draft.as_ref(), path, &known);
            (r.draft_landed(), resumed && r.grouping.is_some())
        };
        if grouped {
            self.read_passes(false);
        }
        if waited {
            self.save_draft();
        }
        self.publish_prepare();
        if first {
            self.go_on();
        }
    }

    /// Cancel, Escape and the GALLERY key: the roll left, asked first while it holds a choice, never while it measures.
    pub(in crate::app) fn leave_roll(self: &Rc<Self>) {
        let (shown, measuring, holds) = {
            let r = &self.state.borrow().prepare;
            (r.shown, r.progress.is_some(), r.holds_choices())
        };
        if !shown || measuring {
            return;
        }
        if !holds {
            return self.drop_roll();
        }
        let message = tr("The measuring window drawn is dropped, and the roll opens again on its first step.");
        self.ask(tr("Discard This Roll's Preparation?"), message, tr("Discard"), true, Pending::Run(Box::new(|c: &Rc<Ctl>| c.drop_roll())));
    }

    /// `leaveRollReference`: refused while measuring; nothing kept, back where the hand came from.
    pub(in crate::app) fn drop_roll(self: &Rc<Self>) {
        {
            let s = self.state.borrow();
            if !s.prepare.shown || s.prepare.progress.is_some() {
                return;
            }
        }
        self.discard_draft();
        self.keep_picker();
        let back = {
            let mut s = self.state.borrow_mut();
            let r = &mut s.prepare;
            r.set_shown(false);
            r.staged = false;
            r.session += 1;
            rgb_passes::release();
            r.tiles.clear();
            r.card = None;
            if let Some(p) = &r.previews {
                p.reset(r.session);
            }
            r.back_to_gallery
        };
        if let Some(w) = self.window() {
            w.global::<App>().set_gallery(back);
        }
        self.publish_prepare();
        self.publish_tiles();
        self.publish_bar();
        self.request_render();
    }

    /// `requireRoll`: a frame never measured, opened in the editor, goes on to Prepare the Roll's window on its
    /// selection or its folder, as PREPARE ROLL does; Cancel then leaves for the gallery.
    pub(in crate::app) fn require_roll(self: &Rc<Self>, path: &str) {
        let picked: Vec<String> = {
            let mut s = self.state.borrow_mut();
            let writable = s.store.writable();
            let settings = s.store.settings();
            if !s.prepare.require || !writable || crate::app::organising::roll_card::measured_or_slide(settings) || settings.sheet.is_some() {
                return;
            }
            let among = std::mem::take(&mut s.prepare.opened_among);
            if among.contains(path) { s.order.iter().filter(|p| among.contains(*p)).cloned().collect() } else { vec![path.to_string()] }
        };
        let path = path.to_string();
        self.roll_of(picked, move |c, paths, left| {
            let still = {
                let gallery = c.window().is_none_or(|w| w.global::<App>().get_gallery());
                let mut s = c.state.borrow_mut();
                s.frame_for(&path).is_some() && s.store.settings().roll_reference.is_none() && !gallery && !s.prepare.shown
            };
            if !still {
                return;
            }
            c.go_on_roll(&paths, left, true);
        });
    }
}

/// The scan's pixel size, read off its container's header.
fn scan_size(path: &str) -> Option<(usize, usize)> {
    oni_decode::container::pixel_size(Path::new(path))
}
