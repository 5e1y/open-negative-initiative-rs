//! Auto White Balance read ahead off the interface thread, so a press on a photo as it reads now lays at once: the photos
//! open on their live settings, the neighbours on their sidecars', a gallery's selection alone.

use crate::editor::reader::Reader;
use crate::studio::Studio;
use futures::StreamExt;
use gpui::Context;
use oni_engine::render::Reading;
use oni_params::{Automation, Opening, Tab};
use oni_settings::PipelineSettings;
use std::path::Path;
use std::sync::atomic::Ordering;

/// The tabs whose strokes, frame and fields the balance is read again for only once they are left.
pub fn read_on_leaving(tab: Tab) -> bool {
    tab.is_tool() || tab == Tab::Roll
}

impl Studio {
    /// The photos open, the one the hand stands on first and measured, then its neighbours in `around`, the next first; a
    /// newer list replaces this one.
    pub fn balance_ahead(&self, around: &[String]) {
        if !self.editing {
            return;
        }
        let (open, live) = (self.path().to_string(), self.store.frames_live());
        let mut frames: Vec<_> = live.iter().filter(|(p, _)| *p == open).map(|(p, s)| (p.clone(), Some(s.clone()), true)).collect();
        frames.extend(live.into_iter().filter(|(p, _)| *p != open).map(|(p, s)| (p, Some(s), false)));
        frames.extend(around.iter().filter(|p| self.store.live(p).is_none()).map(|p| (p.clone(), None, false)));
        oni_engine::measuring::ahead(frames, |_, _| {});
    }

    /// A gesture at rest reads ahead again, unless on a tab read once it is left.
    pub fn balance_at_rest(&self) {
        if !read_on_leaving(self.editor.tab) {
            self.balance_ahead(&self.around());
        }
    }

    /// The photo a press in the gallery leaves selected, read ahead of its opening.
    pub fn balance_selected(&self) {
        oni_engine::measuring::ahead(vec![(self.path().to_string(), None, false)], |_, _| {});
    }

    /// The readings the photo just opened waits on, made in turn on one thread that stops before each once another photo
    /// opened alone; each laid unrecorded as it lands on its photo still open as it was read.
    pub(crate) fn read_for_opening(&mut self, waiting: Vec<(String, &'static dyn Automation)>, cx: &mut Context<Self>) {
        let opening = self.editor.openings.fetch_add(1, Ordering::Relaxed) + 1;
        self.read_for(opening, waiting, cx);
    }

    /// The readings the photos joining the sheet wait on, read as the opening's, stopped by the next photo opened alone.
    pub(crate) fn read_for_joining(&mut self, waiting: Vec<(String, &'static dyn Automation)>, cx: &mut Context<Self>) {
        self.read_for(self.editor.openings.load(Ordering::Relaxed), waiting, cx);
    }

    fn read_for(&mut self, opening: u64, waiting: Vec<(String, &'static dyn Automation)>, cx: &mut Context<Self>) {
        let mut frames: Vec<(String, PipelineSettings, Vec<&'static dyn Automation>)> = Vec::new();
        for (path, a) in waiting {
            match frames.iter_mut().find(|(p, ..)| *p == path) {
                Some((.., all)) => all.push(a),
                None => frames.extend(self.store.live(&path).map(|s| (path, s.clone(), vec![a]))),
            }
        }
        if frames.is_empty() {
            return;
        }
        let openings = self.editor.openings.clone();
        let current = move || openings.load(Ordering::Relaxed) == opening;
        let still = current.clone();
        let read: Vec<_> = frames.iter().map(|(p, s, all)| (p.clone(), s.clone(), all.clone())).collect();
        let (tx, mut rx) = futures::channel::mpsc::unbounded();
        std::thread::Builder::new()
            .name("opening".into())
            .spawn(move || {
                // A decode still waiting for its place gives it up once another photo opened.
                oni_engine::decode_gate::only_while(still.clone());
                for (p, s, all) in read {
                    // The canvas's decode of the photo, run once: the readings wait for it, or make it for the canvas.
                    if still() {
                        oni_engine::render::keep(Path::new(&p), &Reading::of(&s));
                    }
                    for a in all {
                        if !still() || (a.read(&Reader, &p, &s).is_some() && tx.unbounded_send((p.clone(), a)).is_err()) {
                            return;
                        }
                    }
                }
            })
            .expect("opening thread");
        cx.spawn(async move |this, cx| {
            while let Some((path, a)) = rx.next().await {
                let laid = this.update(cx, |this, cx| {
                    let Some(read_on) = frames.iter().find(|(p, ..)| *p == path).map(|(_, s, _)| s) else { return };
                    if !current() || this.store.live(&path) != Some(read_on) {
                        return;
                    }
                    // What an opening lays is no step; a White point read is only kept, for the rests.
                    if let Opening::Lays(next) = a.opening(&Reader, &path, read_on) {
                        this.store.lay_read_balance(&path, &next);
                        this.offer();
                        this.write_at_rest(cx);
                        cx.notify();
                    }
                });
                if laid.is_err() {
                    return;
                }
            }
        })
        .detach();
    }
}
