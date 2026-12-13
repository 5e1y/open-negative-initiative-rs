//! Auto White Balance read ahead off the interface thread, so a press on a photo as it reads now lays at once: the open
//! photo on its live settings, the frames together and its neighbours on their sidecars', a gallery's selection alone.

use crate::editor::reader::Reader;
use crate::studio::Studio;
use futures::StreamExt;
use gpui::Context;
use oni_engine::render::Reading;
use oni_params::{Automation, Opening, Tab};
use std::path::Path;
use std::sync::atomic::Ordering;

/// The tabs whose strokes, frame and fields the balance is read again for only once they are left.
pub fn read_on_leaving(tab: Tab) -> bool {
    tab.is_tool() || tab == Tab::Roll
}

impl Studio {
    /// The open photo, the frames together, then its neighbours in `around`, the next first; a newer list replaces this one.
    pub fn balance_ahead(&self, around: &[String]) {
        if !self.editing {
            return;
        }
        let mut around = around.iter().cloned();
        let open = around.next().unwrap_or_default();
        let mut frames = vec![(open.clone(), Some(self.settings().clone()), true)];
        frames.extend(self.store.together().iter().filter(|p| **p != open).map(|p| (p.clone(), None, false)));
        frames.extend(around.map(|p| (p, None, false)));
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
    /// opened; each laid unrecorded as it lands on the photo still open as it was read.
    pub(crate) fn read_for_opening(&mut self, waiting: Vec<&'static dyn Automation>, cx: &mut Context<Self>) {
        let opening = self.editor.openings.fetch_add(1, Ordering::Relaxed) + 1;
        if waiting.is_empty() {
            return;
        }
        let openings = self.editor.openings.clone();
        let current = move || openings.load(Ordering::Relaxed) == opening;
        let (path, read_on) = (self.path().to_string(), self.settings().clone());
        let (p, s, still) = (path.clone(), read_on.clone(), current.clone());
        let (tx, mut rx) = futures::channel::mpsc::unbounded();
        std::thread::Builder::new()
            .name("opening".into())
            .spawn(move || {
                // A decode still waiting for its place gives it up once another photo opened.
                oni_engine::decode_gate::only_while(still.clone());
                // The canvas's decode of the photo, run once: the readings wait for it, or make it for the canvas.
                if still() {
                    oni_engine::render::keep(Path::new(&p), &Reading::of(&s));
                }
                for a in waiting {
                    if !still() || (a.read(&Reader, &p, &s).is_some() && tx.unbounded_send(a).is_err()) {
                        return;
                    }
                }
            })
            .expect("opening thread");
        cx.spawn(async move |this, cx| {
            while let Some(a) = rx.next().await {
                let laid = this.update(cx, |this, cx| {
                    if !current() || *this.settings() != read_on {
                        return;
                    }
                    // What an opening lays is no step; a White point read is only kept, for the rests.
                    if let Opening::Lays(next) = a.opening(&Reader, &path, &read_on) {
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
