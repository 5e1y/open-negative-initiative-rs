//! Auto White Balance read ahead off the interface thread, so a press on a photo as it reads now lays at once: the open
//! photo on its live settings, the frames together and its neighbours on their sidecars', a gallery's selection alone.

use crate::editor::reader::Reader;
use crate::studio::Studio;
use gpui::Context;
use oni_params::{Automation, Opening, Tab};

/// The tabs whose strokes, frame and fields the balance is read again for only once they are left.
pub fn read_on_leaving(tab: Tab) -> bool {
    tab.is_tool() || tab == Tab::Roll
}

impl Studio {
    /// The open photo, the frames together, then its neighbours, the next first; a newer list replaces this one.
    pub fn balance_ahead(&self) {
        if !self.editing {
            return;
        }
        let mut around = self.around().into_iter();
        let open = around.next().unwrap_or_default();
        let mut frames = vec![(open.clone(), Some(self.settings().clone()), true)];
        frames.extend(self.store.together().iter().filter(|p| **p != open).map(|p| (p.clone(), None, false)));
        frames.extend(around.map(|p| (p, None, false)));
        oni_engine::measuring::ahead(frames, |_, _| {});
    }

    /// A gesture at rest reads ahead again, unless on a tab read once it is left.
    pub fn balance_at_rest(&self) {
        if !read_on_leaving(self.editor.tab) {
            self.balance_ahead();
        }
    }

    /// The photo a press in the gallery leaves selected, read ahead of its opening.
    pub fn balance_selected(&self) {
        oni_engine::measuring::ahead(vec![(self.path().to_string(), None, false)], |_, _| {});
    }

    /// `a`'s reading for the photo just opened, laid unrecorded once it lands on the photo still open as it was read.
    pub(crate) fn read_for_opening(&mut self, a: &'static dyn Automation, cx: &mut Context<Self>) {
        let (path, s) = (self.path().to_string(), self.settings().clone());
        let (tx, rx) = futures::channel::oneshot::channel();
        std::thread::Builder::new()
            .name("opening".into())
            .spawn(move || {
                // The canvas's decode of the photo, run once: the reading waits for it, or makes it for the canvas.
                oni_engine::render::keep(std::path::Path::new(&path), &oni_engine::render::Reading::of(&s));
                let _ = tx.send(a.read(&Reader, &path, &s).map(|_| (path, s)));
            })
            .expect("opening thread");
        cx.spawn(async move |this, cx| {
            let Ok(Some((path, read_on))) = rx.await else { return };
            let _ = this.update(cx, |this, cx| {
                if this.path() != path || *this.settings() != read_on {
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
        })
        .detach();
    }
}
