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

/// A digital photo whose White point was never laid opens on its reading kept, as its Prepare once laid it; whether it
/// waits on that reading.
pub(in crate::app) fn white_on_opening(path: &str, s: &mut PipelineSettings) -> bool {
    let modes = oni_core::auto::Modes::current();
    if !oni_core::auto::white_unlaid(s, modes) {
        return false;
    }
    match oni_core::auto::opened_white(s, crate::measuring::white::kept(path, s), modes) {
        Some(next) => *s = next,
        None => return true,
    }
    false
}

impl Ctl {
    /// The open photo's White point read: a digital photo opened waiting on it takes it, adding no step.
    fn white_heard(self: &Rc<Self>, path: &str) {
        let live = {
            let s = self.state.borrow();
            if s.balancing.white.as_deref() != Some(path) || s.open_path() != Some(path) {
                return;
            }
            s.store.settings().clone()
        };
        self.state.borrow_mut().balancing.white = None;
        let read = crate::measuring::white::kept(path, &live);
        let Some(next) = oni_core::auto::opened_white(&live, read, oni_core::auto::Modes::current()) else { return };
        self.state.borrow_mut().store.lay_read_white(path, &next);
        self.publish(false);
    }

    /// The open photo's reading kept: a photo opened waiting on it takes its choice, or Settings' when it has none, as its
    /// opening would, adding no step; a reading of a state the hand has since moved lays nothing.
    pub(in crate::app) fn balance_heard(self: &Rc<Self>, path: &str) {
        self.white_heard(path);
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
        crate::timing::line(&format!("the open photo's balance {} laid as read", crate::anonymity::token(path)));
        self.state.borrow_mut().store.lay_read_balance(path, &next);
        self.publish(false);
    }
}

/// The tabs whose strokes and fields the balance is read again for only once they are left: the
/// Roll's, the crop's and De-dust's.
const READ_ON_LEAVING: [crate::PanelTab; 4] = [crate::PanelTab::Roll, crate::PanelTab::Crop, crate::PanelTab::Dedust, crate::PanelTab::Scratches];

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
            crate::measuring::ahead(frames, |path| with_shell(move |c| c.balance_heard(&path)));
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
}
