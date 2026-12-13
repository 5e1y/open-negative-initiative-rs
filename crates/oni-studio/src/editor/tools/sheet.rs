//! Edit Together: the photos selected opened as one, laid five to a row as a contact sheet in the photo's place, the
//! store laying every step on all of them; the canvas renders the sheet as it renders a photo.

use crate::editor::canvas::{Job, Together};
use crate::editor::reader::Reader;
use crate::gallery::Moves;
use crate::studio::Studio;
use gpui::Context;
use oni_params::Opening;
use std::collections::{BTreeSet, HashMap};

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

    /// The photos `picked` opened together in the folder's order, the first standing as the open photo, each new one
    /// taking the automations an opening lays and reading those it waits on; one picked opens alone, none leaves the open
    /// photo alone. The selection says what the canvas shows: while files move or writes wait the store refuses frames.
    pub fn join_selection(&mut self, picked: BTreeSet<usize>, cx: &mut Context<Self>) {
        let open = self.index;
        let picked: BTreeSet<usize> = picked.into_iter().filter(|&i| i < self.paths.len()).collect();
        if picked.len() < 2 {
            return self.open_alone(picked.first().copied().unwrap_or(open), cx);
        }
        if self.moving_said(oni_i18n::tr("Sheet")) {
            return cx.notify();
        }
        let paths: Vec<String> = picked.iter().map(|&i| self.paths[i].clone()).collect();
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
            self.index = picked.first().copied().unwrap_or(open);
            self.select(picked, Some(self.index), self.index, Moves::NONE);
            self.arm_for_tab();
            self.lay_split(None, cx);
            self.editor.viewport.fit();
            self.read_for_joining(waiting, cx);
            self.offer();
        }
        self.shown_alone();
        cx.notify();
    }

    /// Photo `i` alone open: one among the frames open left for as it stands, nothing to write first; another walked to.
    fn open_alone(&mut self, i: usize, cx: &mut Context<Self>) {
        if !self.paths.get(i).is_some_and(|p| self.store.paths().contains(p)) {
            return self.walk_onto(i, cx);
        }
        self.index = i;
        if self.leave_together(cx) {
            self.offer();
        }
        self.select_alone(i, Moves::NONE);
        self.shown_alone();
        cx.notify();
    }

    /// The photo open kept as the one photos open together leave for, while it shows alone.
    pub fn shown_alone(&mut self) {
        if self.editing && !self.together() {
            self.editor.alone = Some(self.path().to_string());
        }
    }

    /// The photos open, by their place in the gallery.
    pub fn open_photos(&self) -> BTreeSet<usize> {
        let open: std::collections::HashSet<String> = self.store.paths().into_iter().collect();
        self.paths.iter().enumerate().filter(|(_, p)| open.contains(*p)).map(|(i, _)| i).collect()
    }

    /// The end of the photos open an arrow leaves from: the last going forward, the first going back.
    pub fn together_end(&self, by: isize) -> Option<usize> {
        let open = self.open_photos();
        if by > 0 { open.last().copied() } else { open.first().copied() }
    }

    /// Photos open together left for the photo last shown alone, else the first shown.
    pub fn one_again(&mut self, cx: &mut Context<Self>) {
        let shown = self.shown();
        let last = self.editor.alone.as_ref().and_then(|p| shown.iter().copied().find(|&i| self.paths[i] == *p));
        let Some(i) = last.or(shown.first().copied()) else { return };
        self.open_alone(i, cx);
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

    /// The canvas's job while frames are edited together: every frame on the settings it shows under a hover's preview,
    /// in the folder's order, each numbered by its place in its folder.
    pub fn sheet_job(&self) -> Job {
        let (path, settings) = (self.store.path().unwrap_or_default().to_string(), self.previewed());
        // The store holds its frames in the gallery's order.
        let shown = |(p, s): (String, oni_settings::PipelineSettings)| {
            let previewed = self.previewed_on(&p, &s);
            (p, previewed)
        };
        let frames: Vec<(String, oni_settings::PipelineSettings)> = self.store.frames_live().into_iter().map(shown).collect();
        let paths: Vec<String> = frames.iter().map(|(p, _)| p.clone()).collect();
        let mut folders: HashMap<String, Vec<String>> = HashMap::new();
        for p in &paths {
            let folder = oni_library::paths::parent(p);
            folders.entry(folder.clone()).or_insert_with(|| self.paths.iter().filter(|q| oni_library::paths::parent(q) == folder).cloned().collect());
        }
        let numbers = oni_engine::contact::ranks(&paths, &folders);
        // Every frame's before laid by the one rule the photo alone takes.
        let befores = frames.iter().map(|(p, s)| self.compared(p, s)).collect();
        let sheet = Some(Together { frames, numbers, befores });
        let (size, viewport, coarse) = (self.size.get().0, self.editor.viewport, self.editor.gesture.coarse());
        Job { path, settings, size, viewport, reference: None, levels: self.levels_wanted(), loupe: None, coarse, sheet }
    }
}
