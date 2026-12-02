//! What waits for the disk, and the measures under way off this thread: files moved meanwhile carry the paths each
//! holds, so it lays where its frames now lie, never where they were.

use super::*;
use oni_library::history::Move;

/// What waits for every disk gesture to land, with the paths it acts on, and the moves landed since each measure under
/// way took off.
#[derive(Default)]
pub(in crate::app) struct Waiting {
    pub(in crate::app) after: Vec<(Vec<String>, Box<dyn FnOnce(&Rc<Ctl>, Vec<String>)>)>,
    aloft: HashMap<u64, Vec<Vec<Move>>>,
    taken_off: u64,
}

/// A measure under way off this thread, from its press to its landing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) struct Aloft(u64);

/// The moves to carry a measure's paths through, in the order they landed.
pub(in crate::app) struct Carry(Vec<Vec<Move>>);

impl Waiting {
    /// A measure taking off: the moves landing until it lands are kept for it.
    pub(in crate::app) fn take_off(&mut self) -> Aloft {
        self.taken_off += 1;
        self.aloft.insert(self.taken_off, Vec::new());
        Aloft(self.taken_off)
    }

    /// `moves` landed: every path waiting goes where they put it, and each measure under way keeps them for its landing.
    pub(in crate::app) fn follow(&mut self, moves: &[Move]) {
        let carry = Carry(vec![moves.to_vec()]);
        self.after.iter_mut().flat_map(|(paths, _)| paths.iter_mut()).for_each(|p| *p = carry.path(p));
        self.aloft.values_mut().for_each(|landed| landed.push(moves.to_vec()));
    }
}

impl Carry {
    /// Where `path` lies now.
    pub(in crate::app) fn path(&self, path: &str) -> String {
        self.0.iter().fold(path.to_owned(), |path, moves| {
            let by = moves.iter().find(|m| oni_library::paths::holds(&m.from, &path));
            by.map_or(path.clone(), |m| oni_library::paths::moved(&path, &m.from, &m.to))
        })
    }

    pub(in crate::app) fn paths(&self, paths: Vec<String>) -> Vec<String> {
        paths.into_iter().map(|p| self.path(&p)).collect()
    }

    pub(in crate::app) fn keyed<V>(&self, found: HashMap<String, V>) -> HashMap<String, V> {
        found.into_iter().map(|(p, v)| (self.path(&p), v)).collect()
    }
}

impl Ctl {
    pub(in crate::app) fn take_off(&self) -> Aloft {
        self.state.borrow_mut().org.after_disk.take_off()
    }

    /// The moves landed since `aloft` took off or last asked, to carry what it holds; it stays under way.
    pub(in crate::app) fn moved_since(&self, aloft: Aloft) -> Carry {
        let waiting = &mut self.state.borrow_mut().org.after_disk;
        Carry(waiting.aloft.get_mut(&aloft.0).map(std::mem::take).unwrap_or_default())
    }

    /// `aloft` landed: no move is kept for it any more.
    pub(in crate::app) fn touched_down(&self, aloft: Aloft) {
        self.state.borrow_mut().org.after_disk.aloft.remove(&aloft.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(from: &str, to: &str) -> Move {
        Move { from: from.into(), to: to.into() }
    }

    #[test]
    fn a_path_follows_each_move_in_the_order_they_landed() {
        let carry = Carry(vec![vec![moved("/r/a.tif", "/r/New/a.tif")], vec![moved("/r/New", "/r/Holiday")]]);
        assert_eq!(carry.path("/r/a.tif"), "/r/Holiday/a.tif");
        assert_eq!(carry.path("/r/b.tif"), "/r/b.tif", "a path no move holds stays");
        // Twin: the moves read in the other order miss the folder's rename.
        let reversed = Carry(vec![vec![moved("/r/New", "/r/Holiday")], vec![moved("/r/a.tif", "/r/New/a.tif")]]);
        assert_ne!(reversed.path("/r/a.tif"), "/r/Holiday/a.tif");
    }
}
