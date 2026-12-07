//! A photo opened in the editor: its reads asked of its disk's own thread, then laid here with its thumbnail at once, its
//! preview decoded off the interface thread.

use super::*;

mod answered;
pub(in crate::app) use answered::{UNANSWERED, photos_named};
mod asking;
pub(in crate::app) use asking::opening_awaited;
mod missing;
mod stand_in;

impl Ctl {
    /// The photo `packet` read laid in the store, with no mode; the canvas renders once its negative is decoded. A photo
    /// of a roll never prepared opens nothing: a notice says why where `told`, else the gallery takes it, selected, its
    /// column on the roll's Prepare as; whether it opened. Touches no disk; the opening is timed from its ask, `asked_at`.
    fn land_opening(self: &Rc<Self>, packet: asking::Packet, told: bool, asked_at: Instant) -> bool {
        let asking::Packet { path, read, editable, missing, looked, .. } = packet;
        let path = path.as_str();
        if self.state.borrow().prepare.require && !editable {
            if told {
                self.told(tr("Prepare the Roll"), tr("To edit this photograph, prepare the roll first"));
            } else {
                self.gallery_on(path);
            }
            return false;
        }
        let mosaic = read.mosaic;
        let way = self.walk_way(path);
        // A hand still down lands on the frame it was on; a frame held belongs to the photo left.
        self.let_go_all();
        self.end_frame_gesture();
        self.leave_together();
        self.leave_landed();
        self.leave_modes();
        let remembered = self.remembered_flat_field();
        let default = self.automatic_modes().balance;
        let (failure, stranded) = {
            let mut s = self.state.borrow_mut();
            // The frame left is stranded when it leaves edits kept for the hand that it did not show as kept.
            let leaving = s.store.path().filter(|l| *l != path).map(str::to_string);
            let shown = s.store.shows_kept();
            s.leave_full(path);
            let kept = |s: &State| leaving.as_ref().is_some_and(|l| s.store.unsaved().iter().any(|u| &u.path == l));
            // The flat-field sliders last dialled reach a frame that never had its own; a frame never
            // balanced opens with its measuring window proposed and armed, and on its kept Auto White Balance.
            let (armed, following) = (std::cell::Cell::new(false), std::cell::Cell::new(false));
            let opened = s.store.open_read(path, read, |o| {
                armed.set(asking::adjusted(o, remembered));
                following.set(super::rolls::balance_opened::on_opening(path, o, default, &looked));
            });
            s.balancing.follow = following.get().then(|| path.to_string());
            let away = matches!(opened, Err(oni_settings::sidecar::Error::Held(oni_settings::migrate::Refusal::Away)));
            let opened = opened.err().map(|e| oni_library::refusal::said(&e));
            s.route.armed = armed.get();
            // A frame of its own: nothing the canvas asked of the last one, its distributions included, stands under it.
            let reading = render::Reading::of(s.store.settings());
            let previous = s.frame.take();
            s.frame = Some(frame::Frame { away, walk: way, ..frame::Frame::opened(path, reading, previous) });
            s.org.editing_project = if s.org.projects_surface { s.project_of(path) } else { None };
            s.opened_at = asked_at;
            s.opens += 1;
            s.dust.next_photo();
            s.shelf.hovered = None;
            s.lit = None;
            // Fitted, unless Settings keeps the zoom to walk a roll at 100 % comparing grain.
            s.viewport.next_photo(crate::viewport::KEEP_ZOOM.load(std::sync::atomic::Ordering::Relaxed));
            for slide in &mut s.slides {
                slide.published = None;
            }
            (opened, !shown && kept(&s))
        };
        let read_only = !self.state.borrow_mut().store.writable();
        // Checked before any decode, and said last, so no status of the opening covers it.
        let absent = self.say_missing(path, missing.as_ref());
        if let Some(w) = self.window() {
            w.global::<Canvas>().set_read_only(read_only);
            w.global::<Canvas>().set_failure("".into());
            w.global::<Canvas>().set_convertible(false);
            if !absent {
                w.global::<Canvas>().set_status(tr!("{name} · decoding", name = stem(path)).into());
            }
        }
        match failure {
            Some(message) if !absent => self.say(&message),
            _ => {}
        }
        if absent || !self.stand_in_for(path, mosaic) {
            self.walk_now(path);
            self.show_thumbnail(path);
        }
        self.publish_status();
        self.publish(true);
        self.publish_tree();
        self.schedule_redraw();
        if absent {
            if let Some(f) = self.state.borrow_mut().frame_for(path) {
                f.release_full();
            }
        } else {
            self.decode_open(path);
        }
        if stranded {
            self.ask_unsaved();
        }
        self.prefetch_neighbours(path);
        self.journal_opened(path);
        if !absent {
            self.channels_owed();
        }
        true
    }

    /// The gallery on `path`, selected, the editor left as any leaving leaves it, its edits kept.
    fn gallery_on(self: &Rc<Self>, path: &str) {
        self.leave_editor();
        self.state.borrow_mut().designate(path);
        self.publish_tiles();
        self.publish_organising();
        self.publish_tree();
        self.publish_bar();
    }

    /// The two frames either side of the one opened, the next first, decoded into the disk cache behind the hand's own,
    /// so a step to one, or two quick steps, read their decode back rather than LibRaw's; a later opening drops the rest.
    fn prefetch_neighbours(&self, path: &str) {
        let near = self.state.borrow().neighbours(path);
        self.decode_ahead(near);
    }

    /// The photo the gallery's selection settles on alone, decoded into the disk cache and its balance read ahead of its
    /// opening: a double click's first press starts it, and the opening waits for that decode rather than running LibRaw again.
    pub(in crate::app) fn prefetch_selected(&self) {
        let one = {
            let s = self.state.borrow();
            let selection = &s.shown_picks().selection;
            (selection.len() == 1).then(|| selection.iter().next().cloned()).flatten()
        };
        if let Some(path) = one.filter(|p| self.state.borrow().open_path() != Some(p.as_str())) {
            self.decode_ahead(vec![path.clone()]);
            self.balance_ahead_with(Some(path));
        }
    }

    /// `paths`' RAWs decoded in turn behind the hand's own, each under the reading its opening asks: the first `IN_MEMORY`
    /// laid on the GPU among the previews kept, the rest into the disk cache; asked again, the former paths are dropped.
    fn decode_ahead(&self, paths: Vec<String>) {
        let mine = self.state.borrow().asks.near.next();
        let done = self.state.borrow().near_done.clone();
        let (engine, previews) = (self.engine.clone(), self.state.borrow().previews.clone());
        let standing = self.stand_in_side().map(|side| (side, self.state.borrow().screen));
        std::thread::spawn(move || {
            crate::decode_gate::in_background();
            let near: Vec<String> = paths.into_iter().filter(|p| oni_decode::route(Path::new(p.as_str())) == oni_decode::Branch::Mosaic).collect();
            if let Some((side, screen)) = standing {
                stood_ahead(&previews, &near, side, screen, || mine.current());
            }
            if decoded_ahead(&engine, &previews, near, || mine.current()) {
                done.fetch_max(mine.number(), std::sync::atomic::Ordering::Relaxed);
            }
        });
    }

    /// The open frame's preview: the one kept, else a decode off this thread by the reading its
    /// settings ask for.
    pub(super) fn decode_open(self: &Rc<Self>, path: &str) {
        let (previews, converted) = {
            let mut s = self.state.borrow_mut();
            let Some(f) = s.frame_for(path) else { return };
            let converted = f.reading.clone();
            (s.previews.clone(), converted)
        };
        let known = previews.lock().expect("previews").get(path, &converted);
        if let Some(negative) = known {
            self.install_negative(path, negative, None);
            self.publish_readouts([Field::GrainSize]);
            if self.downloaded(path) {
                return;
            }
            self.request_render();
            return self.balance_ahead();
        }
        let path = path.to_string();
        let engine = self.engine.clone();
        let ticket = crate::decode_gate::PREVIEW.ask();
        std::thread::spawn(move || {
            let Some(prepared) = crate::decode_gate::PREVIEW.run(ticket, || prepared_timed(&engine, &path, converted.clone())) else { return };
            let ms = |d: std::time::Duration| d.as_secs_f64() * 1000.0;
            let prepared = prepared.map(|(prepared, [read, laid])| {
                let photo = crate::anonymity::token(&path);
                crate::timing::line(&format!("the open's preview {photo}: decoded in {:.0} ms, laid on the GPU in {:.0} ms", ms(read), ms(laid)));
                prepared
            });
            with_shell(move |c| c.opening_decoded(&path, &converted, prepared));
        });
    }

    /// Whether `path`, opened read-only as its original was in the cloud, is looked at again now that its decode has the
    /// file, off this thread: its sidecar brought first, the frame opens again editable on it, else renders as it is.
    fn downloaded(self: &Rc<Self>, path: &str) -> bool {
        let away = self.state.borrow_mut().frame_for(path).is_some_and(|f| std::mem::take(&mut f.away));
        if away {
            let path = path.to_string();
            std::thread::spawn(move || {
                crate::migration::bring(&path);
                let mosaic = oni_decode::decodes_via_mosaic(Path::new(&path));
                let still = oni_settings::sidecar::read(Path::new(&path), mosaic).is_ok_and(|l| l.held_back == Some(oni_settings::migrate::Refusal::Away));
                with_shell(move |c| c.brought(&path, still));
            });
        }
        away
    }

    /// `downloaded`'s look landed: the frame still open opens again where its sidecar was brought, else renders.
    fn brought(self: &Rc<Self>, path: &str, still: bool) {
        if self.state.borrow().open_path() != Some(path) || opening_awaited() {
            return;
        }
        if !still {
            self.open_photo(path);
            return;
        }
        self.request_render();
        self.publish_roll_tab();
        self.balance_ahead();
    }

    /// A preview decode of `path` under `reading`, kept among the previews and installed only while the
    /// open frame is `path` read so; public so a check lands one by hand.
    pub fn opening_decoded(self: &Rc<Self>, path: &str, reading: &render::Reading, prepared: Result<(Arc<Negative>, Option<oni_graph::Source>), String>) {
        if let Ok((negative, _)) = &prepared {
            self.state.borrow().previews.lock().expect("previews").insert(path.to_string(), reading.clone(), negative.clone());
        }
        // A decode under a reading the frame has since left installs nothing and blanks nothing.
        if !self.state.borrow_mut().wants(path, reading) {
            return;
        }
        match prepared {
            Ok((negative, full)) => {
                self.install_negative(path, negative, full);
                // Grain size reads in the scan's pixels, which the decode gives.
                self.publish_readouts([Field::GrainSize]);
                if self.downloaded(path) {
                    return;
                }
                self.request_render();
                self.publish_roll_tab();
                self.balance_ahead();
            }
            Err(e) => self.decode_failed(path, e),
        }
    }

    /// The open frame's decode laid in, a whole one kept as its full resolution, and the menus that read
    /// it published: a render landing where the last one lay publishes nothing.
    fn install_negative(self: &Rc<Self>, path: &str, negative: Arc<Negative>, full: Option<oni_graph::Source>) {
        let installed = match self.state.borrow_mut().frame_for(path) {
            Some(f) => {
                if f.full.is_none() {
                    f.full = full;
                }
                f.negative = Some(negative);
                f.decoded_at.get_or_insert_with(Instant::now);
                true
            }
            None => false,
        };
        if installed {
            self.publish_menus();
        }
    }

    /// `redecode()`: the open frame read again once its sidecar names another reading.
    pub(super) fn redecode(self: &Rc<Self>) {
        let Some(path) = self.state.borrow().open_path().map(str::to_string) else { return };
        {
            let mut s = self.state.borrow_mut();
            let reading = render::Reading::of(s.store.settings());
            if let Some(f) = s.frame_for(&path) {
                f.reread(reading);
            }
            s.previews.lock().expect("previews").remove(&path);
            s.full_failed.remove(&path);
        }
        self.decode_open(&path);
    }
}

/// The photos either side of the one open, kept in memory as the photos opened last are, so a step to one lands at once.
const IN_MEMORY: usize = 2;

/// `near`'s JPEGs framed as their sidecars frame them, kept among `previews` while `wanted` holds, before any decode: an
/// opening lays one in its first frame.
fn stood_ahead(previews: &Arc<Mutex<render::Previews>>, near: &[String], side: usize, screen: crate::display::Screen, wanted: impl Fn() -> bool) {
    for p in near {
        if !wanted() {
            return;
        }
        let mosaic = oni_decode::decodes_via_mosaic(Path::new(p));
        let geometry = oni_settings::sidecar::read(Path::new(p), mosaic).map(|l| l.settings.geometry).unwrap_or_default();
        if previews.lock().is_ok_and(|k| k.stand_in(p, &geometry).is_some()) {
            continue;
        }
        if let Some(made) = stand_in::framed_stand_in(p, side, screen, &geometry)
            && let Ok(mut kept) = previews.lock()
        {
            kept.keep_stand_in(p.clone(), made);
        }
    }
}

/// `near` decoded in turn while `wanted` holds, the first `IN_MEMORY` laid among `previews`, the rest kept on disk alone;
/// whether all were.
fn decoded_ahead(engine: &render::Shared, previews: &Arc<Mutex<render::Previews>>, near: Vec<String>, wanted: impl Fn() -> bool) -> bool {
    for (i, p) in near.into_iter().enumerate() {
        if !wanted() {
            return false;
        }
        let reading = render::sidecar_reading(Path::new(&p));
        if i >= IN_MEMORY {
            render::keep(Path::new(&p), &reading);
            continue;
        }
        if previews.lock().is_ok_and(|k| k.holds_read(&p, &reading)) {
            continue;
        }
        if let Ok((negative, _)) = super::workers::prepared_keeping(engine, &p, reading.clone())
            && wanted()
            && let Ok(mut kept) = previews.lock()
        {
            kept.insert(p, reading, negative);
        }
    }
    true
}

#[cfg(test)]
mod ahead_tests;
