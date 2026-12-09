//! The history column: the open photo's edits as keys, newest on top, and a press laying the photo, with every photo
//! the step wrote, back on the state it left, those photos opened together; a second key added compares the two.

use super::*;
use crate::app::frame::Choice;
use oni_ui::{Historic, HistoryPill};

impl Ctl {
    /// The open photo's edits as the column shows them; set only when they changed, so a drag re-lays no column.
    pub(in crate::app) fn publish_history(&self) {
        let Some(w) = self.window() else { return };
        let pills: Vec<HistoryPill> = {
            let s = self.state.borrow();
            let Some(path) = s.open_path() else { return w.global::<Historic>().set_pills(Default::default()) };
            let shown = s.store.history().shown(path);
            let current = shown.standing.checked_sub(1);
            // Compare's before shows as the state shown does.
            let before = s.frame.as_ref().and_then(|f| f.versus()).map(|(before, _)| before);
            let versions: Vec<&str> = s.store.versions().iter().map(|v| v.name.as_str()).collect();
            let pill = |(at, entry): (usize, &oni_library::history::Entry)| {
                let name = super::menus::step_name(entry.step, Some(path)).unwrap_or_else(|| tr("Edits").to_owned());
                let several = entry.step.after.len();
                HistoryPill {
                    mark: entry.mark as i32,
                    // A version laid reads as the version's own key does.
                    letters: if versions.contains(&name.as_str()) { oni_core::versions::letters(&name) } else { name.chars().take(3).collect() }.into(),
                    name: if several > 1 { tr!("{setting}, {n} photos", setting = name, n = several) } else { name }.into(),
                    standing: at < shown.standing,
                    shown: Some(at) == current || before == Some(Choice::Step(entry.mark)),
                }
            };
            shown.steps.iter().enumerate().rev().map(pill).collect()
        };
        let historic = w.global::<Historic>();
        if !historic.get_pills().iter().eq(pills.iter().cloned()) {
            historic.set_pills(std::rc::Rc::new(slint::VecModel::from(pills)).into());
        }
    }

    /// A key of the column pressed: the photos its step wrote laid back on the state it left them in, one step the
    /// keys take back, then opened together where it wrote several; chosen as a version is.
    pub(in crate::app) fn history_picked(self: &Rc<Self>, mark: i32, adding: bool) {
        let Ok(mark) = u64::try_from(mark) else { return };
        let (paths, name) = {
            let s = self.state.borrow();
            let Some(step) = s.store.history().step(mark) else { return };
            let open = s.open_path();
            let name = super::menus::step_name(step, open).unwrap_or_else(|| tr("Edits").to_owned());
            (step.after.keys().cloned().collect::<Vec<String>>(), name)
        };
        let label = tr!("Back to {setting}", setting = name);
        self.pressed(Choice::Step(mark), adding, || {
            self.gesture(&paths, move |store| store.back_to(mark, label));
            let together = self.state.borrow().together.as_ref().is_some_and(|g| g.is(&paths));
            if paths.len() > 1 && !together {
                self.edit_together(paths);
            }
        });
    }
}
