//! The library's file made once where none stands, as a first launch finds it: the favourites shown at once, then the
//! list made from them, the folder opened last and the folders the indexes saw converted, landing under the hand's changes.

use crate::library::leads::aside;
use crate::studio::Studio;
use gpui::Context;
use oni_engine::preferences::{OPENED_FOLDER, Preferences};
use oni_library::navigator::Computer;
use oni_library::paths;
use oni_library::places::{self, Places};
use std::path::Path;

impl Studio {
    /// The library made from `favourites` off the interface thread, as a folder looked at may wait on its disk.
    pub(crate) fn make_library(&mut self, favourites: Places, cx: &mut Context<Self>) {
        let opened = Preferences::load(&self.support).string(OPENED_FOLDER).map(|p| paths::normal(p).into_owned());
        let caches = oni_engine::system::caches();
        // ONI's own folders are none of the person's.
        let own = [self.support.as_path(), caches.as_path()].map(|p| paths::normal(&p.to_string_lossy()).into_owned());
        let shown = favourites.clone();
        let make = move || {
            let (converted, computer) = (oni_library::index::listed::converted(&caches), Computer::system());
            let library = places::imported(&favourites, opened.as_deref(), &converted, |p| places::listable(p, &own, &computer, |q| Path::new(q).is_dir()));
            let (from, kept) = (favourites.places.len(), library.places.len());
            oni_engine::timing::line(&format!("library: made from {from} favourites and {} folders converted, {kept} kept", converted.len()));
            library
        };
        aside("library", make, move |this, made, cx| this.library_made(&shown, made, cx), cx);
    }

    /// The library made lands under what the hand did meanwhile: a favourite taken off stays off, a folder opened joins
    /// it; then it is kept and written, unless the support folder went meanwhile, a check's own.
    fn library_made(&mut self, favourites: &Places, made: Places, cx: &mut Context<Self>) {
        let support = self.support.clone();
        let Some(nav) = self.gallery.sides.nav.as_mut() else { return };
        let shown = std::mem::take(&mut nav.library);
        let mut library = made;
        for gone in favourites.places.iter().filter(|f| !shown.places.iter().any(|p| p.path == f.path)) {
            library.remove(&gone.path);
        }
        for place in shown.places {
            library.put_back(place);
        }
        (nav.library, nav.kept) = (library, support.is_dir());
        self.library_saved();
        cx.notify();
    }
}
