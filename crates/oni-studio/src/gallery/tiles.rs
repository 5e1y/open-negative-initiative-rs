//! The tiles held in memory by photo: past `HELD` the half least recently shown is let go, never a tile on screen nor
//! one just landed, and a tile let go is read back from its file once shown again.

use crate::studio::Studio;
use gpui::{App, Bounds, IntoElement, Pixels, RenderImage, Styled, Window, canvas};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

/// Tiles held: 273 KB each at 320 × 213, about 270 MB, which an 8 GB Mac can spare.
pub const HELD: usize = 1000;

pub struct Tiles {
    held: HashMap<String, Arc<RenderImage>>,
    /// Each tile's last showing on the clock, noted as the screen lays it; a tile never shown has none.
    used: Rc<RefCell<HashMap<String, u64>>>,
    clock: Rc<Cell<u64>>,
    /// The photos a view showed without their tile and asked again, shown as they land.
    asked: Rc<RefCell<HashSet<String>>>,
    /// The photos whose tile landed since the folder was laid, held still or let go.
    made: HashSet<String>,
    /// The photos whose tile could not be made since the folder was laid, asked no more.
    failed: HashSet<String>,
    limit: usize,
}

impl Default for Tiles {
    fn default() -> Tiles {
        Tiles::holding(HELD)
    }
}

/// `path` noted shown now.
fn note(used: &RefCell<HashMap<String, u64>>, clock: &Cell<u64>, path: &str) {
    clock.set(clock.get() + 1);
    used.borrow_mut().insert(path.to_string(), clock.get());
}

impl Tiles {
    fn holding(limit: usize) -> Tiles {
        let (made, failed) = (HashSet::new(), HashSet::new());
        Tiles { held: HashMap::new(), used: Rc::default(), clock: Rc::default(), asked: Rc::default(), made, failed, limit }
    }

    pub fn get(&self, path: &str) -> Option<&Arc<RenderImage>> {
        self.held.get(path)
    }

    pub fn contains_key(&self, path: impl AsRef<str>) -> bool {
        self.held.contains_key(path.as_ref())
    }

    pub fn len(&self) -> usize {
        self.held.len()
    }

    /// Whether `path`'s tile landed since the folder was laid, held still or let go, or could not be made.
    pub fn made(&self, path: &str) -> bool {
        self.made.contains(path) || self.failed.contains(path)
    }

    /// `path`'s tile found impossible to make, so the count of tiles made ends and no view asks it again.
    pub fn failed(&mut self, path: String) {
        self.failed.insert(path);
    }

    /// `path`'s tile noted shown, so a tile on screen outlives one scrolled past.
    pub fn seen(&self, path: &str) {
        note(&self.used, &self.clock, path);
    }

    /// `tile` held for `path`, noted shown where a view waits on it (`in_view`, or asked again); the pictures let go: the
    /// one it replaces and, past the limit, the half least recently shown, the tile just landed kept.
    pub fn insert(&mut self, path: String, tile: Arc<RenderImage>, in_view: bool) -> Vec<Arc<RenderImage>> {
        if self.asked.borrow_mut().remove(&path) || in_view {
            note(&self.used, &self.clock, &path);
        }
        self.failed.remove(&path);
        self.made.insert(path.clone());
        let mut gone: Vec<Arc<RenderImage>> = self.held.insert(path.clone(), tile).into_iter().collect();
        if self.held.len() > self.limit {
            let stale = {
                let used = self.used.borrow();
                let mut by_use: Vec<(u64, &String)> = self.held.keys().filter(|p| **p != path).map(|p| (used.get(p).copied().unwrap_or(0), p)).collect();
                by_use.sort_unstable();
                let n = self.held.len() - self.limit / 2;
                by_use.into_iter().take(n).map(|(_, p)| p.clone()).collect::<Vec<_>>()
            };
            for old in stale {
                self.used.borrow_mut().remove(&old);
                gone.extend(self.held.remove(&old));
            }
        }
        gone
    }

    /// Every tile let go, as a folder is laid in place of the one shown.
    pub fn drain(&mut self) -> Vec<Arc<RenderImage>> {
        self.used.borrow_mut().clear();
        self.asked.borrow_mut().clear();
        self.made.clear();
        self.failed.clear();
        self.held.drain().map(|(_, t)| t).collect()
    }

    /// The tiles `keep` refuses let go, handed back for the atlas to drop too.
    pub fn retain(&mut self, mut keep: impl FnMut(&String) -> bool) -> Vec<Arc<RenderImage>> {
        let gone: Vec<String> = self.held.keys().filter(|p| !keep(p)).cloned().collect();
        let mut used = self.used.borrow_mut();
        gone.iter().filter_map(|p| { used.remove(p); self.held.remove(p) }).collect()
    }
}

impl Studio {
    /// `path`'s tile as the screen shows it, noted shown; one let go asked again, one that cannot be made never.
    pub(crate) fn shown_tile(&self, path: &str) -> Option<Arc<RenderImage>> {
        let tile = self.gallery.tiles.get(path).cloned();
        match tile {
            Some(_) => self.gallery.tiles.seen(path),
            None if self.gallery.tiles.failed.contains(path) => {}
            None => self.ask_shown(path),
        }
        tile
    }

    /// `path`'s tile asked first, for a view that shows it.
    fn ask_shown(&self, path: &str) {
        self.gallery.tiles.asked.borrow_mut().insert(path.to_string());
        self.gallery.drawer.ask_first(path);
    }

    /// Laid over a tile's picture in a list drawn whole: painted inside the list's view, its tile is noted shown, or
    /// asked again where it was let go.
    pub(crate) fn tile_watch(&self, path: &str) -> impl IntoElement + use<> {
        let tiles = &self.gallery.tiles;
        let (used, clock, asked, drawer) = (tiles.used.clone(), tiles.clock.clone(), tiles.asked.clone(), self.gallery.drawer.clone());
        let (path, held, lost) = (path.to_string(), tiles.contains_key(path), tiles.failed.contains(path));
        let watch = move |bounds: Bounds<Pixels>, window: &mut Window, _: &mut App| {
            if !window.content_mask().bounds.intersects(&bounds) {
                return;
            }
            if held {
                note(&used, &clock, &path);
            } else if !lost && asked.borrow_mut().insert(path.clone()) {
                drawer.ask_first(&path);
            }
        };
        canvas(watch, |_, (), _, _| {}).absolute().size_full()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tile() -> Arc<RenderImage> {
        Arc::new(RenderImage::new(vec![image::Frame::new(image::RgbaImage::new(1, 1))]))
    }

    fn held(tiles: &Tiles, paths: &[&str]) -> Vec<bool> {
        paths.iter().map(|p| tiles.contains_key(p)).collect()
    }

    #[test]
    fn past_the_limit_the_half_least_recently_shown_is_let_go_never_a_tile_on_screen_nor_one_just_landed() {
        let mut tiles = Tiles::holding(4);
        for p in ["A", "B", "C", "D"] {
            assert!(tiles.insert(p.into(), tile(), false).is_empty(), "twin: within the limit nothing is let go");
        }
        tiles.seen("A");
        // Five held over four: down to two, A shown and E just landed, though never shown.
        assert_eq!(tiles.insert("E".into(), tile(), false).len(), 3);
        assert_eq!(held(&tiles, &["A", "B", "C", "D", "E"]), [true, false, false, false, true]);
        // A tile landing in view outlives one shown before it, then tiles landing unseen.
        tiles.insert("F".into(), tile(), true);
        tiles.insert("G".into(), tile(), false);
        tiles.insert("H".into(), tile(), false);
        assert_eq!(held(&tiles, &["A", "E", "F", "G", "H"]), [false, false, true, false, true]);
        assert!(["B", "C", "D"].iter().all(|p| tiles.made(p)), "a tile let go still counts as made");
        assert!(tiles.drain().len() == 2 && !tiles.made("A"), "a folder laid anew forgets them all");
    }

    #[test]
    fn a_tile_that_cannot_be_made_counts_made_until_one_lands_or_the_folder_goes() {
        let mut tiles = Tiles::holding(4);
        assert!(!tiles.made("X"), "twin: a tile never landed is not made");
        tiles.failed("X".into());
        assert!(tiles.made("X") && !tiles.contains_key("X"), "a tile that cannot be made ends the count, held nowhere");
        tiles.insert("X".into(), tile(), false);
        assert!(tiles.made("X") && !tiles.failed.contains("X"), "a tile landing at last is made");
        tiles.failed("Y".into());
        tiles.drain();
        assert!(!tiles.made("Y"), "a folder laid anew asks it again");
    }
}
