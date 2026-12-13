//! Edit Together: the photos selected opened as one, laid five to a row as a contact sheet in the photo's place, the
//! store laying every step on all of them; the canvas renders the sheet as it renders a photo.

use crate::editor::canvas::{Job, Together};
use crate::editor::reader::Reader;
use crate::gallery::Moves;
use crate::studio::Studio;
use gpui::Context;
use oni_params::Opening;
use std::collections::{BTreeSet, HashMap};

/// What the editor keeps of the frames together: each slider's span over them, read once a frame is laid out.
#[derive(Default)]
pub struct Sheet {
    pub spans: HashMap<&'static str, (f32, f32)>,
}

impl Studio {
    pub fn together(&self) -> bool {
        self.store.several()
    }

    /// The status line's words while frames are edited together: how many.
    pub fn together_words(&self) -> Option<String> {
        self.together().then(|| oni_i18n::tr!("{count} frames together", count = self.store.paths().len()))
    }

    /// The frames together whose source the canvas decoded, and how many there are, while some still decode.
    pub fn together_loading(&self) -> Option<(usize, usize)> {
        let (done, all) = *self.renderer.together.lock().ok()?;
        (self.together() && done < all).then_some((done, all))
    }

    /// Each slider's span over the frames together, from the value the panel shows; none where every frame reads it.
    pub fn together_spans(&self) -> HashMap<&'static str, (f32, f32)> {
        if !self.together() {
            return HashMap::new();
        }
        let (live, open) = (self.store.frames_live(), self.settings());
        let span = |p: &'static oni_params::Param| {
            let k = p.slider()?;
            let at = k.knob.get(open);
            let (lo, hi) = live.iter().map(|(_, l)| k.knob.get(l) - at).fold((0.0f32, 0.0f32), |(lo, hi), d| (lo.min(d), hi.max(d)));
            (hi - lo > 1e-6).then_some((p.id, (lo, hi)))
        };
        oni_params::all().iter().filter_map(span).collect()
    }

    /// The photos `picked` open together, the one the hand stands on first so the panel reads it, the rest in the folder's
    /// order, each new one taking the automations an opening lays and reading those it waits on; that photo alone leaves
    /// the sheet. The selection says what the canvas shows: while files move or writes wait the store refuses frames.
    pub fn join_selection(&mut self, picked: BTreeSet<usize>, cx: &mut Context<Self>) {
        let open = self.index;
        if picked.iter().all(|&i| i == open) {
            if self.leave_together(cx) {
                self.offer();
            }
            self.select_alone(open, Moves::NONE);
            return cx.notify();
        }
        if self.moving_said(oni_i18n::tr("Sheet")) {
            return cx.notify();
        }
        let picked: BTreeSet<usize> = picked.into_iter().chain([open]).filter(|&i| i < self.paths.len()).collect();
        let order = picked.iter().copied().filter(|&i| i == open).chain(picked.iter().copied().filter(|&i| i != open));
        let paths: Vec<String> = order.map(|i| self.paths[i].clone()).collect();
        let mut waiting = Vec::new();
        let joined = self.store.open_frames(&paths, |path, s| {
            for a in oni_params::automations() {
                match a.opening(&Reader, path, s) {
                    Opening::Lays(next) => *s = next,
                    Opening::Reads => waiting.push((path.to_string(), a)),
                    Opening::Stays => {}
                }
            }
        });
        if joined == oni_core::store::Joined::Joined {
            self.redraw_written();
            self.select(picked, Some(open), open, Moves::NONE);
            self.lay_split(None, cx);
            self.editor.viewport.fit();
            self.read_for_joining(waiting, cx);
            self.offer();
        }
        cx.notify();
    }

    /// The open photo alone again, the frame a roll prepared landed on left, the frames drawn let go; whether a sheet was
    /// left, which the caller renders once the photo it shows is read.
    pub fn leave_together(&mut self, cx: &mut Context<Self>) -> bool {
        self.prepare.landed = None;
        let left = self.together();
        if left {
            self.store.open_frames(&[self.path().to_string()], |_, _| {});
            self.redraw_written();
            // A sheet is the selection shown together: once left, the photo open is all that is picked.
            self.select_alone(self.index, Moves::NONE);
            self.editor.viewport.fit();
        }
        cx.notify();
        left
    }

    /// The canvas's job while frames are edited together: every frame on the settings it shows, the panel's frame on its
    /// preview, in the folder's order, each numbered by its place in its folder.
    pub fn sheet_job(&self) -> Job {
        let (path, settings) = (self.store.path().unwrap_or_default().to_string(), self.previewed());
        let mut frames: Vec<(String, oni_settings::PipelineSettings)> =
            self.store.frames_live().into_iter().map(|(p, s)| if p == path { (p, settings.clone()) } else { (p, s) }).collect();
        let at = |p: &String| self.paths.iter().position(|q| q == p).unwrap_or(usize::MAX);
        frames.sort_by_key(|(p, _)| at(p));
        let paths: Vec<String> = frames.iter().map(|(p, _)| p.clone()).collect();
        let mut folders: HashMap<String, Vec<String>> = HashMap::new();
        for p in &paths {
            let folder = oni_library::paths::parent(p);
            folders.entry(folder.clone()).or_insert_with(|| self.paths.iter().filter(|q| oni_library::paths::parent(q) == folder).cloned().collect());
        }
        let numbers = oni_engine::contact::ranks(&paths, &folders);
        let sheet = Some(Together { frames, numbers, compare: self.editor.split.is_some() });
        let (size, viewport, coarse) = (self.size.get().0, self.editor.viewport, self.editor.gesture.coarse());
        Job { path, settings, size, viewport, reference: None, levels: false, loupe: None, coarse, sheet }
    }
}
