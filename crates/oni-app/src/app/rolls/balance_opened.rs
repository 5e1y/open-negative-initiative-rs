//! Auto White Balance read ahead and as a photo opens: one reading, kept in its sidecar, laid at once where it is kept for
//! the photo as it reads now, else read off the interface thread and laid as it lands; a choice clicked then lays it unread.

use super::*;

/// The photo as it opens on its kept reading (`balance::opened`), Settings' choice its default; whether it waits on a
/// reading instead, none being kept for it as it reads now.
pub(in crate::app) fn on_opening(path: &str, s: &mut PipelineSettings, default: Option<oni_core::balance::Auto>) -> bool {
    let outcome = crate::measuring::kept(path, s);
    if let Some(next) = oni_core::balance::opened(s, outcome.as_ref(), default) {
        *s = next;
    }
    outcome.is_none()
}

impl Ctl {
    /// The open photo's reading kept: a photo opened waiting on it takes its choice, or Settings' when it has none, as one
    /// step; a reading of a state the hand has since moved lays nothing, the photo laid again at its next opening.
    pub(in crate::app) fn balance_heard(self: &Rc<Self>, path: &str) {
        let live = {
            let s = self.state.borrow();
            if s.balancing.follow.as_deref() != Some(path) || s.open_path() != Some(path) || s.balancing.run.is_some() {
                return;
            }
            s.store.settings().clone()
        };
        self.state.borrow_mut().balancing.follow = None;
        let Some(outcome) = crate::measuring::kept(path, &live) else { return };
        let Some(next) = oni_core::balance::opened(&live, Some(&outcome), self.automatic_modes().balance) else { return };
        let Some(auto) = next.balance_mode else { return };
        self.land_balance(&[path.to_string()], Strategy::Each, auto, &HashMap::from([(path.to_string(), outcome)]));
    }
}

impl Ctl {
    /// The open photo's Auto White Point read: kept as the White point its rests lay where its Prepare kept none, no step
    /// and nothing shown moved.
    pub(in crate::app) fn white_heard(self: &Rc<Self>, path: &str) {
        if !self.automatic_modes().white {
            return;
        }
        {
            let mut s = self.state.borrow_mut();
            if s.open_path() != Some(path) || s.store.settings().auto_white_point.is_some() {
                return;
            }
            let Some(white) = crate::measuring::white::kept(path, s.store.settings()) else { return };
            s.store.keep_auto_white(path, white);
        }
        self.publish(false);
    }
}

/// The tabs whose strokes and fields the balance is read again for only once they are left: the
/// Roll's, the crop's and De-dust's.
const READ_ON_LEAVING: [crate::PanelTab; 3] = [crate::PanelTab::Roll, crate::PanelTab::Crop, crate::PanelTab::Dedust];

impl Ctl {
    /// Every frame shown read ahead for the balance key: the open one first, on its live settings and with its measuring
    /// copy, then those together whose sources stand and its neighbours, on their sidecars'; the open one laid as it lands.
    pub(in crate::app) fn balance_ahead(&self) {
        self.balance_ahead_with(None);
    }

    /// `balance_ahead`, the photo the gallery's selection settles on read last.
    pub(in crate::app) fn balance_ahead_with(&self, selected: Option<String>) {
        let frames = {
            let s = self.state.borrow();
            let mut frames = Vec::new();
            if let Some(open) = s.open_path().map(str::to_string) {
                frames.push((open.clone(), Some(s.store.settings().clone()), true));
                if let Some(g) = s.together.as_ref() {
                    frames.extend(g.decoded().filter(|p| **p != open).map(|p| (p.clone(), None, false)));
                }
                frames.extend(s.neighbours(&open).into_iter().map(|p| (p, None, false)));
            }
            frames.extend(selected.map(|p| (p, None, false)));
            frames
        };
        if !frames.is_empty() {
            crate::measuring::ahead(frames, |path| {
                with_shell(move |c| {
                    c.white_heard(&path);
                    c.balance_heard(&path);
                })
            });
        }
    }

    /// The balance read again as a gesture that may move it ends, at the hand's rest, unless on a tab
    /// read again only once left.
    pub(in crate::app) fn balance_at_rest(&self) {
        if !READ_ON_LEAVING.contains(&self.state.borrow().route.shown) {
            self.balance_ahead();
        }
    }

    /// A tab left: one read again only once left asks the balance again, once.
    pub(in crate::app) fn balance_on_leaving(&self, left: crate::PanelTab, now: crate::PanelTab) {
        if left != now && READ_ON_LEAVING.contains(&left) {
            self.balance_ahead();
        }
    }

    /// The open photo's balance followed from its next reading, as after its opening: what a rest lays on a reading not
    /// kept yet is laid again on it once read, as a press would.
    pub(in crate::app) fn follow_balance(&self) {
        let open = self.state.borrow().open_path().map(str::to_string);
        if let Some(path) = open {
            self.state.borrow_mut().balancing.follow = Some(path);
            self.balance_ahead();
        }
    }
}
