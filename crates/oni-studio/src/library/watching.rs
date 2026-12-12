//! What another app changes on the disk shows by itself: the folder shown watched whole, the library's unfolded folders a
//! level down; a burst lists those again and reads the folder shown again off the interface thread, its view kept. A disk
//! on the network tells no change, so the folder's listing is also compared as the window comes back to the front.

use crate::library::leads::aside;
use crate::studio::Studio;
use futures::StreamExt;
use gpui::{Context, Window};
use oni_library::navigator::Computer;
use oni_library::paths;
use oni_library::watching::{self, Listing, Pace, Touched, Watch};
use std::collections::HashSet;
use std::path::Path;

/// The library's unfolded folders watched at most, the deepest dropped first: each holds a stream of its own.
const FLAT_WATCHES: usize = 32;

/// The watch and what it holds; the read the folder shown is owed; the photos Refresh counts its answer against; the
/// folder's listing as the window left the front, and whether a look at it runs, as a disk that hangs holds one thread.
#[derive(Default)]
pub struct Fresh {
    watch: Option<Watch>,
    watched: (Vec<String>, Vec<String>),
    owed: Option<Owed>,
    pub(crate) refreshing: Option<HashSet<String>>,
    left: Option<(String, Listing)>,
    looking: bool,
}

/// A read owed to `folder`, as a change came while a read, a gesture's writes, a Prepare or an export held it, or while
/// it did not show; `open`, the photo it would take from under the editor, which it waits on.
struct Owed {
    folder: String,
    open: Option<String>,
}

impl Studio {
    /// The watches, the leads and a read owed brought up to date with what the window shows; reads no disk here.
    pub fn lay_files(&mut self, cx: &mut Context<Self>) {
        self.lay_watch(cx);
        self.lay_leads(cx);
        self.read_owed(cx);
    }

    /// The folder the gallery shows as a folder, none while the ONI Trash or a project shows.
    pub(crate) fn folder_shown(&self) -> Option<String> {
        let surface = !self.gallery.trash_open && self.projects.showing.is_none();
        surface.then(|| self.shown_folder()).filter(|f| !f.is_empty())
    }

    /// Whether a read, a gesture's writes, a Prepare or an export holds the folder shown until it lands.
    fn folder_held(&self) -> bool {
        self.loading.reading.is_some() || self.disk_busy.is_some() || self.prepare.progress.is_some() || self.export.running.is_some()
    }

    /// The watches made to follow the folder shown, whole, and the library's unfolded folders, a level down.
    fn lay_watch(&mut self, cx: &mut Context<Self>) {
        let deep: Vec<String> = self.folder_shown().into_iter().collect();
        let Some(nav) = self.gallery.sides.nav.as_ref() else { return };
        let mut flat: Vec<String> = nav.rows.iter().map(|(r, _)| r).filter(|r| nav.model.unfolded.contains(*r)).cloned().collect();
        flat.retain(|f| !deep.iter().any(|d| paths::holds(d, f)));
        flat.sort();
        flat.dedup();
        flat.sort_by_key(|f| f.matches(['/', '\\']).count());
        flat.truncate(FLAT_WATCHES);
        let fresh = &mut self.gallery.fresh;
        if fresh.watched == (deep.clone(), flat.clone()) {
            return;
        }
        fresh.watched = (deep.clone(), flat.clone());
        let watch = fresh.watch.get_or_insert_with(|| {
            let (tx, mut rx) = futures::channel::mpsc::unbounded::<Touched>();
            cx.spawn(async move |this, cx| {
                while let Some(touched) = rx.next().await {
                    if this.update(cx, |this, cx| this.disk_changed(touched, cx)).is_err() {
                        return;
                    }
                }
            })
            .detach();
            Watch::start(Computer::system(), Pace::APP, move |touched| drop(tx.unbounded_send(touched)))
        });
        watch.set(deep, flat);
    }

    /// The watches made again whole, as a folder back needs: a watch asked on a folder away was dropped.
    pub(crate) fn rewatch_anew(&mut self) {
        self.gallery.fresh.watched = Default::default();
    }

    /// A burst the watches told: the library's folders it touched listed again, the folder shown read again.
    fn disk_changed(&mut self, touched: Touched, cx: &mut Context<Self>) {
        if let Some(nav) = self.gallery.sides.nav.as_mut() {
            touched.flat.iter().for_each(|f| nav.model.list(f, true));
        }
        // A folder away is read again once a folder above it moved, as it may be back.
        let (shown, away) = (self.shown_folder(), self.away_shown().is_some());
        let above = |f: &String| away && paths::holds(f, &shown);
        if touched.deep.iter().any(|d| paths::same(d, &shown)) || touched.flat.iter().any(above) {
            self.read_shown_again(cx);
        }
        cx.notify();
    }

    /// The folder shown read again off this thread, the view kept as it stands when the read lands; owed while a read,
    /// a gesture's writes, a Prepare or an export holds it.
    pub(crate) fn read_shown_again(&mut self, cx: &mut Context<Self>) {
        let Some(folder) = self.folder_shown() else { return };
        if self.folder_held() {
            return self.owe_read(folder, None);
        }
        self.read_folder(Path::new(&folder), true, cx);
    }

    /// `folder` owed a read, which waits on `open` while the editor shows that photo.
    pub(crate) fn owe_read(&mut self, folder: String, open: Option<String>) {
        self.gallery.fresh.owed = Some(Owed { folder, open });
    }

    /// A read of `folder` begins: what it was owed is read by it.
    pub(crate) fn owed_read(&mut self, folder: &str) {
        if self.gallery.fresh.owed.as_ref().is_some_and(|o| paths::same(&o.folder, folder)) {
            self.gallery.fresh.owed = None;
        }
    }

    /// The read owed run once its folder shows, nothing holds it and the editor left the photo it would take.
    fn read_owed(&mut self, cx: &mut Context<Self>) {
        let Some(owed) = self.gallery.fresh.owed.as_ref() else { return };
        let shows = self.folder_shown().is_some_and(|f| paths::same(&f, &owed.folder));
        let waits = self.editing && owed.open.as_deref() == Some(self.path());
        if shows && !waits && !self.folder_held() {
            self.read_shown_again(cx);
        }
    }

    /// The window followed to the back and to the front.
    pub fn watch_returns(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.observe_window_activation(window, |this, window, cx| this.window_turned(window.is_window_active(), cx)).detach();
    }

    /// To the back, the folder shown listed off this thread; to the front, listed again and read again when a photo or a
    /// folder came, went or was renamed meanwhile.
    fn window_turned(&mut self, front: bool, cx: &mut Context<Self>) {
        let Some(folder) = self.folder_shown().filter(|_| !self.gallery.fresh.looking) else { return };
        let before = match self.gallery.fresh.left.take() {
            _ if !front => None,
            Some((f, before)) if paths::same(&f, &folder) => Some(before),
            _ => return,
        };
        self.gallery.fresh.looking = true;
        let at = folder.clone();
        aside("listing", move || watching::listing(&at), move |this, now, cx| {
            this.gallery.fresh.looking = false;
            let Some(before) = before else {
                this.gallery.fresh.left = now.map(|l| (folder, l));
                return;
            };
            if returned_moved(&before, now.as_ref()) && this.folder_shown().is_some_and(|f| paths::same(&f, &folder)) {
                this.read_shown_again(cx);
            }
        }, cx);
    }
}

/// Whether the folder's listing as the window came back differs from the one kept as it left: a folder the disk now
/// refuses has moved too.
pub fn returned_moved(before: &Listing, now: Option<&Listing>) -> bool {
    now.is_none_or(|now| now != before)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_return_reads_again_only_once_the_listing_moved() {
        let before: Listing = [("/S/Roll 8".to_string(), vec!["A.NEF".to_string()])].into();
        let mut added = before.clone();
        added.get_mut("/S/Roll 8").unwrap().push("B.NEF".into());
        assert!(returned_moved(&before, Some(&added)), "a photo came");
        assert!(returned_moved(&before, None), "the disk refuses it now");
        assert!(!returned_moved(&before, Some(&before.clone())), "twin: nothing moved, nothing read");
    }
}
