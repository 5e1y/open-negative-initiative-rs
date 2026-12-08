//! The gallery: its layout, the visible tiles, opening a tile and the medals written from it.

use super::*;
use super::organising::reach;

#[path = "together.rs"]
pub(super) mod together;

impl Ctl {
    // MARK: - The gallery

    pub(super) fn relayout(&self) {
        {
            let mut s = self.state.borrow_mut();
            let groups: Vec<(String, String, usize)> =
                s.org.bands.iter().map(|b| (b.title.clone(), b.caption.clone(), b.entries.len())).collect();
            s.layout = Layout::new(&groups, s.columns, s.grid.0, Metrics::GALLERY);
            s.scroll = s.layout.clamped(s.scroll, s.grid.1);
        }
        self.publish_tiles();
    }

    /// `land(through:)` back from the editor: the open photo centred, else the top; the ONI Trash
    /// names no open photo.
    pub(super) fn land_gallery(&self) {
        {
            let mut s = self.state.borrow_mut();
            // The archive's tree beside the photo is gone, and its pick with it.
            s.org.tree_pick = crate::tree_pick::TreePick::default();
            let open = s.open_path().map(str::to_string).filter(|_| !s.trash_shown());
            let at = open.and_then(|p| s.order.iter().position(|o| *o == p));
            s.scroll = s.layout.landing(at, s.grid.1);
        }
        self.publish_tiles();
    }

    /// A thumbnail drawn again onto the cells already showing its photo, the only ones it changes.
    pub(super) fn relay_thumbnail(&self, fingerprint: &str) {
        self.fill_tree_thumbnails(Some(fingerprint));
        let Some(w) = self.window() else { return };
        let model = w.global::<Library>().get_tiles();
        let Some(rows) = model.as_any().downcast_ref::<VecModel<Tile>>() else { return };
        let s = self.state.borrow();
        let Some(picture) = s.thumbs.get(fingerprint) else { return };
        for at in 0..rows.row_count() {
            let Some(mut row) = rows.row_data(at) else { continue };
            let shows = s.order.get(row.index as usize).and_then(|p| s.fingerprints.get(p)).is_some_and(|f| f == fingerprint);
            if shows && row.width > 0.0 {
                row.picture = reach::shown(&s.org.seen, fingerprint, picture.clone(), row.missing);
                rows.set_row_data(at, row);
            }
        }
    }

    /// A thumbnail landed reaches the roll's cells too; its tiles and rows took it in place, so the
    /// grid is not laid again for each of a folder's thumbnails.
    pub(super) fn thumbnail_reached(&self, fingerprint: &str) {
        self.relay_thumbnail(fingerprint);
        if self.state.borrow().prepare.shown {
            self.publish_prepare();
        }
    }

    /// The cells in view and one row either side, the only tiles Slint is given.
    pub(super) fn publish_tiles(&self) {
        // Every change of the picks lays the tiles: the sidebar's rows follow them here.
        self.mark_tree();
        self.fill_tree_thumbnails(None);
        // A thumbnail landed reaches the roll's cells too, which read the same memory.
        if self.state.borrow().prepare.shown {
            self.publish_prepare();
        }
        let Some(w) = self.window() else { return };
        let lib = w.global::<Library>();
        let mut s = self.state.borrow_mut();
        let range = s.layout.cells(s.scroll, s.grid.1);
        // A cell reads the folder, never renders: a photo with no file waits for the pass or an edit.
        let mut asking = Vec::new();
        for i in range.clone() {
            let Some(fingerprint) = s.order.get(i).and_then(|p| s.fingerprints.get(p)) else { continue };
            if !fingerprint.starts_with(thumbnails::PENDING) && !s.thumbs.contains(fingerprint) && !s.asked.contains(fingerprint) {
                asking.push(fingerprint.clone());
            }
        }
        for fingerprint in asking {
            s.asked.insert(fingerprint.clone());
            let _ = s.disk.send(fingerprint);
        }
        let flags = Ctl::tile_flags(&s);
        // The photo Return and the arrows act on, which the keyboard's ring marks.
        let target = crate::picking::open_target(s.shown_picks().cursor.as_deref(), &s.shown_picks().selection, &s.order);
        let tiles: Vec<Tile> = range
            .clone()
            .filter_map(|i| {
                let frame = s.layout.frame(i)?;
                let path = s.order.get(i)?;
                let missing = flags.get(path).is_some_and(|f| f.1);
                let fingerprint = s.fingerprints.get(path);
                let picture = fingerprint.and_then(|f| Some(reach::shown(&s.org.seen, f, s.thumbs.get(f)?, missing))).unwrap_or_default();
                let (away, note, gone_pass) = s.tile_marks(path);
                Some(Tile {
                    index: i as i32,
                    x: frame.x,
                    y: frame.y,
                    width: frame.width,
                    height: s.layout.tile.1,
                    picture,
                    caption: stem(path).into(),
                    selected: s.shown_picks().selection.contains(path),
                    medal: flags.get(path).map_or(0, |f| f.0),
                    missing,
                    away,
                    note,
                    rgb: flags.get(path).is_some_and(|f| f.2),
                    gone_pass,
                    companion: companion(&s, path).into(),
                    cursor: target.as_deref() == Some(path.as_str()),
                })
            })
            .collect();
        let headers = s.layout.headers(s.scroll, s.grid.1);
        // One field at a time: the pinned heading carries it while it covers its band's own.
        let pinned = s.layout.pinned(s.scroll).map(|(i, _)| i);
        let headings: Vec<Heading> = headers
            .map(|i| {
                let b = &s.layout.bands[i];
                let renaming = s.heading_renamed(i) && pinned != Some(i);
                Heading { y: b.top, title: b.title.clone().into(), caption: b.caption.clone().into(), renaming }
            })
            .collect();
        let slots = range.len().max(s.layout.slots(s.grid.1));
        // The ONI Trash's photos take no medal, as its status bar offers none.
        lib.set_tiles_rated(!s.trash_shown());
        s.visible = range;
        let (height, scroll) = (s.layout.height, s.scroll);
        drop(s);
        lay_tiles(&lib, tiles, slots);
        set_headings(&lib, headings);
        self.publish_pinned();
        lib.set_content_height(height);
        lib.set_scroll(scroll);
        self.aim_flight();
    }

    /// The heading held at the grid's top, which follows every scroll, the offset's alone too.
    pub(super) fn publish_pinned(&self) {
        let Some(w) = self.window() else { return };
        let pinned = {
            let s = self.state.borrow();
            s.layout.pinned(s.scroll).map(|(i, y)| (y, s.layout.bands[i].title.clone(), s.layout.bands[i].caption.clone(), s.heading_renamed(i)))
        };
        let lib = w.global::<Library>();
        lib.set_pinned_shown(pinned.is_some());
        if let Some((y, title, caption, renaming)) = pinned {
            lib.set_pinned_y(y);
            lib.set_pinned_title(title.into());
            lib.set_pinned_caption(caption.into());
            lib.set_pinned_renaming(renaming);
        }
    }

    pub(super) fn tile_clicked(self: &Rc<Self>, i: usize, toggle: bool, extend: bool) {
        self.click(i, toggle, extend);
    }

    pub(super) fn tile_opened(self: &Rc<Self>, i: usize) {
        let path = self.state.borrow().order.get(i).cloned();
        if let Some(path) = path {
            self.open_in_editor(&path);
        }
    }

    /// `takeOff`: `load(_:)` unless the photo is the one open, then `mode = .editor`; the one open shown again opens as
    /// a loaded one does, with no mode. A photo of a roll never prepared opens nothing: its roll's Prepare as is the way in.
    pub(super) fn open_in_editor(self: &Rc<Self>, path: &str) -> bool {
        self.open_in_editor_then(path, |_| {})
    }

    /// `open_in_editor`, `then` run once the editor shows the photo: at once where it is open, else as its opening lands.
    pub(super) fn open_in_editor_then(self: &Rc<Self>, path: &str, then: impl FnOnce(&Rc<Ctl>) + 'static) -> bool {
        // A photo may be on its way to another folder: it opens once the move has landed.
        if self.busy_said(tr("Edit")) {
            return false;
        }
        let gallery = self.window().is_some_and(|w| w.global::<App>().get_gallery());
        let together = self.state.borrow().selected();
        let together = if together.len() > 1 && together.iter().any(|p| p == path) { together } else { Vec::new() };
        let reopened = self.state.borrow().open_path() == Some(path) && self.aims_at(path);
        let shown = path.to_string();
        let entered = move |c: &Rc<Ctl>| {
            c.entered(&shown, together, reopened);
            then(c);
        };
        // From the gallery a notice says why; from the editor the opening itself returns to the gallery.
        if !reopened {
            self.state.borrow_mut().designate(path);
            return if gallery { self.open_photo_told(path, entered) } else { self.open_photo_then(path, entered) };
        }
        let refused = {
            let s = self.state.borrow();
            s.prepare.require && !crate::app::organising::roll_card::editable_settings(s.store.writable(), s.store.settings())
        };
        if gallery && refused {
            self.told(tr("Prepare the Roll"), tr("To edit this photograph, prepare the roll first"));
            return false;
        }
        self.state.borrow_mut().designate(path);
        entered(self);
        true
    }

    /// The editor on `path` once it opened, or `reopened` as it was, the frames `together` beside it.
    fn entered(self: &Rc<Self>, path: &str, together: Vec<String>, reopened: bool) {
        if self.window().is_some_and(|w| w.global::<App>().get_gallery()) {
            self.state.borrow_mut().chosen_in_gallery();
            self.fly_into_editor(path);
        }
        if reopened {
            self.leave_modes();
        }
        self.edit_together(together);
        if let Some(w) = self.window() {
            w.global::<App>().set_gallery(false);
        }
        self.land_tree_request();
        self.publish_bar();
        self.publish_tiles();
    }

    /// A key of the rating filter: every photo, or those wearing that one medal, never a tier above.
    pub(super) fn filter_picked(self: &Rc<Self>, medal: i32) {
        self.state.borrow_mut().filter.medal = Some(library::medal_of(medal)).filter(|m| *m != Medal::None);
        self.lay_archive();
        self.publish_bar();
    }

    /// `applyMedal`: the selection's sidecars and index rows, in the gallery and the editor alike.
    pub(super) fn label(self: &Rc<Self>, medal: Medal) {
        let targets = self.state.borrow().selected();
        self.label_paths(&targets, medal);
    }

    /// One gallery step, as every gesture on photos: Undo takes the medals back.
    pub(super) fn label_paths(self: &Rc<Self>, targets: &[String], label: Medal) {
        if self.busy_said(tr("Something Went Wrong")) {
            return;
        }
        // A medal on many photos labels them off this thread, the load bar counting them.
        let (written, parked) = {
            let store = &mut self.state.borrow_mut().store;
            store.defer_rewrites(true);
            let written = store.lay_medal(targets, label);
            store.defer_rewrites(false);
            (written, store.parked())
        };
        let labelled = move |c: &Rc<Ctl>, written: Vec<String>, reread: Option<library::Reread>| {
            if let Some(message) = c.state.borrow_mut().store.failure.take() {
                c.told(tr("Something Went Wrong"), &message);
            }
            c.journal_medal(&written, label);
            match reread {
                Some(reread) => c.reread_landed(&written, reread),
                None => c.reread(&written),
            }
        };
        match parked {
            Some(deferred) => self.rewrite_off(tr("Writing…"), deferred, Vec::new(), move |c, _, written, reread| labelled(c, written, Some(reread))),
            None => labelled(self, written, None),
        }
    }
}

/// The first read of a launch landed whole: the tidy runs once, whichever folder it was.
static TIDIED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

impl Ctl {
    /// Once a launch, off this thread: the index's dead rows pruned and the thumbnails no row claims
    /// swept (`library::tidy`); the opened folder and the library's folders keep their rows for Locate and Forget.
    pub(super) fn tidy_once(&self) {
        if TIDIED.swap(true, Ordering::Relaxed) {
            return;
        }
        let (index_path, keeper, support, computer, kept) = {
            let s = self.state.borrow();
            let mut kept: Vec<String> = s.opened().into_iter().map(str::to_owned).collect();
            kept.extend(s.nav.library.paths());
            (s.index_path.clone(), s.rereads.keeper().clone(), s.support.clone(), s.nav.computer.clone(), kept)
        };
        let _ = std::thread::Builder::new().name("tidying".into()).spawn(move || {
            crate::decode_gate::in_background();
            // The rows the window handed its keeper are laid first, so none is pruned under a name it just left.
            keeper.settled();
            let Some(index) = LibraryIndex::open(&index_path) else { return };
            let sweeping = library::tidy::settled(&index, &index_path);
            let done = library::tidy::tidy(&index, &support, &computer, &kept, sweeping);
            crate::timing::line(&format!("tidy: {} rows pruned, {} thumbnails swept", done.pruned, done.swept));
            if done.pruned > 0 {
                with_shell(|c| c.read_library());
            }
        });
    }
}

/// Row by row into the model shown: a heading typed over keeps its field while the tiles are laid again.
fn set_headings(lib: &Library, headings: Vec<Heading>) {
    let model = lib.get_headings();
    if let Some(shown) = model.as_any().downcast_ref::<VecModel<Heading>>()
        && shown.row_count() == headings.len()
    {
        for (i, h) in headings.into_iter().enumerate() {
            if shown.row_data(i).as_ref() != Some(&h) {
                shown.set_row_data(i, h);
            }
        }
        return;
    }
    lib.set_headings(ModelRc::new(VecModel::from(headings)));
}

/// The grid's tiles in one kept model, each photo in the slot its index keeps while in view: a scroll
/// or a pick rewrites only the cells that changed, and Slint uploads no unchanged thumbnail again.
fn lay_tiles(lib: &Library, tiles: Vec<Tile>, slots: usize) {
    let slots = slots.max(1);
    let model = lib.get_tiles();
    let kept = model.as_any().downcast_ref::<VecModel<Tile>>().filter(|m| m.row_count() == slots);
    let Some(kept) = kept else {
        let mut rows = vec![Tile::default(); slots];
        for tile in tiles {
            let at = tile.index as usize % slots;
            rows[at] = tile;
        }
        return lib.set_tiles(ModelRc::new(VecModel::from(rows)));
    };
    let mut rows: Vec<Option<Tile>> = vec![None; slots];
    for tile in tiles {
        let at = tile.index as usize % slots;
        rows[at] = Some(tile);
    }
    for (at, row) in rows.into_iter().enumerate() {
        let new = row.unwrap_or_default();
        let old = kept.row_data(at).unwrap_or_default();
        if !same_tile(&old, &new) {
            kept.set_row_data(at, new);
        }
    }
}

/// A RAW+JPEG pair's mark on its RAW's tile, its JPEG's extension: `+JPG`.
fn companion(s: &State, path: &str) -> String {
    let jpeg = s.archive.as_ref().and_then(|a| a.companions.get(path));
    jpeg.map(|j| format!("+{}", oni_library::paths::extension(j).to_uppercase())).unwrap_or_default()
}

/// The same cell but for its picture, which only a landing thumbnail changes (`relay_thumbnail`)
/// once the cell holds one; comparing pictures would read every pixel of every tile.
fn same_tile(old: &Tile, new: &Tile) -> bool {
    let held = old.picture.size().width > 0 || new.picture.size().width == 0;
    let place = (old.index, old.x, old.y, old.width, old.height) == (new.index, new.x, new.y, new.width, new.height);
    let marks = (old.selected, old.cursor, old.medal, old.missing, old.rgb) == (new.selected, new.cursor, new.medal, new.missing, new.rgb);
    let words = (old.away, &old.note, &old.gone_pass, &old.companion) == (new.away, &new.note, &new.gone_pass, &new.companion);
    held && place && marks && words && old.caption == new.caption
}


#[cfg(test)]
mod tests {
    use super::*;

    fn picture(side: u32) -> Image {
        Image::from_rgba8(slint::SharedPixelBuffer::new(side, side))
    }

    #[test]
    fn a_cell_is_rewritten_only_when_more_than_its_held_picture_changes() {
        let tile = Tile { index: 7, width: 100.0, picture: picture(4), caption: "DSC_1".into(), ..Tile::default() };
        // Its picture drawn again goes through the relay, and a pending one never blanks a held one.
        assert!(same_tile(&tile, &Tile { picture: picture(8), ..tile.clone() }));
        assert!(same_tile(&tile, &Tile { picture: Image::default(), ..tile.clone() }));
        // Twins: a pick, a move or a first picture each rewrite the cell.
        assert!(!same_tile(&tile, &Tile { selected: true, ..tile.clone() }));
        assert!(!same_tile(&tile, &Tile { cursor: true, ..tile.clone() }), "the keyboard's ring moving rewrites the cell");
        assert!(!same_tile(&tile, &Tile { index: 8, ..tile.clone() }));
        let pending = Tile { picture: Image::default(), ..tile.clone() };
        assert!(!same_tile(&pending, &tile));
    }
}
