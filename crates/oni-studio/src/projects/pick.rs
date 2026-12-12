//! The projects tree's own picks, as the Finder's sidebar gathers rows: ⌘ adds a row or takes it out, ⇧ reaches from the
//! row last pressed to the one pressed now, a plain press lets the pick go and anchors there.

use std::collections::HashSet;
use std::hash::Hash;

/// The rows picked apart from the ring, and the row the next ⇧ reaches from.
#[derive(Clone, Debug)]
pub struct TreePick<T> {
    pub selection: HashSet<T>,
    pub anchor: Option<T>,
}

impl<T> Default for TreePick<T> {
    fn default() -> Self {
        TreePick { selection: HashSet::new(), anchor: None }
    }
}

impl<T: Clone + Eq + Hash> TreePick<T> {
    /// A press on `id` among the rows shown in `order`: whether it picked, a plain press emptying the pick and
    /// anchoring on the row instead.
    pub fn click(&mut self, id: &T, order: &[T], command: bool, shift: bool) -> bool {
        if command {
            // The row a plain press anchored on joins the first ⌘ pick.
            if self.selection.is_empty()
                && let Some(anchor) = self.anchor.clone().filter(|a| a != id)
            {
                self.selection.insert(anchor);
            }
            if !self.selection.remove(id) {
                self.selection.insert(id.clone());
            }
            self.anchor = Some(id.clone());
            return true;
        }
        if shift && let Some(extended) = self.extended(id, order) {
            self.selection = extended;
            return true;
        }
        self.selection.clear();
        self.anchor = Some(id.clone());
        false
    }

    /// The rows from the anchor to `id` added to the pick; none while the anchor is not shown.
    fn extended(&self, id: &T, order: &[T]) -> Option<HashSet<T>> {
        let to = order.iter().position(|r| r == id)?;
        let from = order.iter().position(|r| Some(r) == self.anchor.as_ref())?;
        let mut next = self.selection.clone();
        next.extend(order[from.min(to)..=from.max(to)].iter().cloned());
        Some(next)
    }

    /// The pick let go, as a press elsewhere does; the anchor stays for a ⇧ after it.
    pub fn clear(&mut self) {
        self.selection.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_and_shift_gather_rows_as_the_finder_does() {
        let order = ["a", "b", "c", "d"];
        let mut pick = TreePick::default();
        assert!(!pick.click(&"b", &order, false, false), "a plain press picks nothing and anchors");
        assert!(pick.click(&"d", &order, true, false));
        assert_eq!(pick.selection, HashSet::from(["b", "d"]), "the anchored row joins the first ⌘ pick");
        assert!(pick.click(&"b", &order, true, false));
        assert_eq!(pick.selection, HashSet::from(["d"]), "⌘ on a picked row takes it out");
        assert!(pick.click(&"a", &order, false, true));
        assert_eq!(pick.selection, HashSet::from(["a", "b", "d"]), "⇧ adds the rows from b, the last pressed, to a");
        // Twin: a plain press lets the whole pick go.
        assert!(!pick.click(&"c", &order, false, false));
        assert!(pick.selection.is_empty());
        // Twin: ⇧ with no anchor shown picks nothing and anchors there.
        let mut lone = TreePick { selection: HashSet::new(), anchor: Some("z") };
        assert!(!lone.click(&"a", &order, false, true));
        assert_eq!(lone.anchor, Some("a"));
    }
}
