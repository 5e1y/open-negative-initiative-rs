//! The grid's keys: the arrows, Return and ⌘A.

use super::*;

impl Ctl {
    /// Whether ⌘A in the grid would pick nothing more: the roll is picked whole already.
    pub(in crate::app) fn grid_whole(&self) -> bool {
        let s = self.state.borrow();
        if s.trash_shown() || s.picks.selection.len() < 2 {
            return false;
        }
        let keys = s.whole_groups();
        let focus = s.open_path().and_then(|c| keys.iter().find(|(_, p)| p.iter().any(|x| x == c))).map(|(k, _)| k.clone());
        crate::picking::select_all(&keys, &s.picks.selection, focus.as_ref()) == s.picks.selection
    }

    /// The arrows, Return and ⌘A, while the gallery shows: Return alone opens the editor (owner's call).
    pub(in crate::app) fn grid_key(self: &Rc<Self>, text: &str, command: bool, shift: bool, bare: bool, repeat: bool) -> bool {
        let key = match text {
            "\u{F702}" if !command => GridKey::Left,
            "\u{F703}" if !command => GridKey::Right,
            "\u{F700}" if !command => GridKey::Up,
            "\u{F701}" if !command => GridKey::Down,
            "\r" | "\n" => GridKey::Open { repeat, modified: !bare },
            "a" | "A" if command && !shift => GridKey::SelectAll,
            _ => return false,
        };
        let (outcome, trash) = {
            let mut s = self.state.borrow_mut();
            let keys = if matches!(key, GridKey::SelectAll) { s.whole_groups() } else { s.band_keys() };
            let order = s.order.clone();
            let shown = Shown { order: &order, groups: &keys, columns: s.layout.columns };
            let current = s.open_path().map(str::to_string);
            let focus = current.as_deref().and_then(|c| keys.iter().find(|(_, p)| p.iter().any(|x| x == c))).map(|(k, _)| k.clone());
            let trash = s.trash_shown();
            let shift_held = shift && !matches!(key, GridKey::SelectAll);
            if !trash {
                s.chosen_in_gallery();
            }
            (s.shown_picks_mut().key(key, shift_held, &shown, current.as_deref(), focus.as_deref()), trash)
        };
        let Some(outcome) = outcome else { return false };
        match outcome {
            Outcome::Open(path) if !trash => {
                self.open_in_editor(&path);
            }
            Outcome::Reveal(at) => {
                let mut s = self.state.borrow_mut();
                if let Some(top) = s.layout.reveal(at, s.scroll, s.grid.1) {
                    s.scroll = top;
                }
            }
            _ => {}
        }
        self.publish_tiles();
        self.publish_organising();
        self.publish_bar();
        true
    }
}

impl State {
    /// The groups ⌘A completes: the grid's bands, or under a rating filter everything it shows as one.
    fn whole_groups(&self) -> Vec<(String, Vec<String>)> {
        self.filter_shows().map_or_else(|| self.band_keys(), |shown| vec![(String::new(), shown)])
    }
}
