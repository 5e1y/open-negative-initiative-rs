//! The versions a photo keeps in its sidecar, on top of the history column: the pin keeps the state shown or forgets
//! the version it stands on, a version pressed lays the photo on it; a second key added, a version's or a step's,
//! compares the two by name.

use super::*;
use crate::app::frame::Choice;
use oni_core::parameters::version_on;
use oni_settings::{Date, PipelineSettings, Version};
use oni_ui::{Canvas, Historic, VersionPill};

/// A version's key: its name's first letter and the number it ends on, "V2" for "Version 2", else its first three letters.
pub(super) fn letters(name: &str) -> String {
    let number: String = name.chars().rev().take_while(char::is_ascii_digit).collect::<Vec<_>>().into_iter().rev().collect();
    match name.chars().next() {
        Some(first) if !number.is_empty() && number.len() < name.len() => format!("{first}{number}"),
        _ => name.chars().take(3).collect(),
    }
}

/// The first "Version n" no version of the photo is named.
fn next_name(versions: &[Version]) -> String {
    (1..).map(|n: usize| tr!("Version {n}", n = n)).find(|name| versions.iter().all(|v| &v.name != name)).unwrap_or_default()
}

/// Where the photo stands on `kept`, a version's state or a step's: laying it would move nothing.
fn stands_on(kept: &PipelineSettings, settings: &PipelineSettings) -> bool {
    &version_on(kept, settings) == settings
}

impl Ctl {
    /// The open photo's versions on the column, the pin lit where the photo stands on one, and two compared named
    /// over the split; set only when they changed.
    pub(in crate::app) fn publish_versions(&self) {
        let Some(w) = self.window() else { return };
        let (pills, kept, keeps, versus) = {
            let s = self.state.borrow();
            let (versions, settings) = (s.store.versions(), s.store.settings());
            let versus = s.frame.as_ref().and_then(|f| f.versus());
            // A version shows where the photo stands on it, or on Compare's before; a choice an edit has left shows none.
            let shown = |at: usize, v: &Version| versus.is_some_and(|(b, _)| b == Choice::Version(at)) || stands_on(&v.settings, settings);
            let pill = |(at, v): (usize, &Version)| VersionPill { letters: letters(&v.name).into(), name: v.name.clone().into(), shown: shown(at, v) };
            let pills: Vec<VersionPill> = versions.iter().enumerate().map(pill).collect();
            let named = versus.and_then(|(before, after)| s.chosen_state(before).zip(s.chosen_state(after)));
            // The after is the choice's while the photo stands on it; an edit since makes it the after again.
            let names = named.map(|((before, _), (after, laid))| (before, if stands_on(&laid, settings) { after } else { String::new() }));
            (pills, versions.iter().any(|v| stands_on(&v.settings, settings)), s.store.takes_hands(), names.unwrap_or_default())
        };
        let historic = w.global::<Historic>();
        if !historic.get_versions().iter().eq(pills.iter().cloned()) {
            historic.set_versions(std::rc::Rc::new(slint::VecModel::from(pills)).into());
        }
        historic.set_kept(kept);
        historic.set_keeps(keeps);
        let canvas = w.global::<Canvas>();
        canvas.set_versus_before(versus.0.into());
        canvas.set_versus_after(versus.1.into());
    }

    /// The pin: the state shown kept as a new version, the one chosen, or the version it stands on forgotten.
    pub(in crate::app) fn keep_version(self: &Rc<Self>) {
        let chosen = {
            let mut s = self.state.borrow_mut();
            if s.store.path().is_none() || !s.store.takes_hands() {
                return;
            }
            let settings = s.store.settings().clone();
            let mut versions = s.store.versions().to_vec();
            let chosen = match versions.iter().position(|v| stands_on(&v.settings, &settings)) {
                Some(at) => {
                    versions.remove(at);
                    Vec::new()
                }
                None => {
                    versions.push(Version { name: next_name(&versions), kept_at: Date::now(), settings });
                    vec![Choice::Version(versions.len() - 1)]
                }
            };
            s.store.set_versions(versions);
            chosen
        };
        self.choose(|c| *c = chosen);
    }

    /// A version's corner cross: it is forgotten, the others chosen staying chosen.
    pub(in crate::app) fn forget_version(self: &Rc<Self>, at: i32) {
        let Ok(at) = usize::try_from(at) else { return };
        {
            let mut s = self.state.borrow_mut();
            let mut versions = s.store.versions().to_vec();
            if !s.store.takes_hands() || at >= versions.len() {
                return;
            }
            versions.remove(at);
            s.store.set_versions(versions);
        }
        let after = |c: &Choice| match *c {
            Choice::Version(v) if v > at => Choice::Version(v - 1),
            c => c,
        };
        self.choose(|chosen| *chosen = chosen.iter().filter(|c| **c != Choice::Version(at)).map(after).collect());
    }

    /// A version pressed: the photo laid on it, the one chosen.
    pub(in crate::app) fn version_chosen(self: &Rc<Self>, at: i32, adding: bool) {
        let Ok(at) = usize::try_from(at) else { return };
        let (path, version) = {
            let s = self.state.borrow();
            let (Some(version), Some(path)) = (s.store.versions().get(at).cloned(), s.store.path().map(str::to_string)) else { return };
            (path, version)
        };
        let (name, settings) = (version.name, version.settings);
        self.pressed(Choice::Version(at), adding, || self.gesture(std::slice::from_ref(&path), |store| store.lay_version(&path, settings, name)));
    }

    /// A key of the column pressed, `lay` laying the photo on its state: the one chosen; added with a modifier to the
    /// one chosen, the two compared, the earlier on the before; added again, let go.
    pub(in crate::app) fn pressed(self: &Rc<Self>, choice: Choice, adding: bool, lay: impl FnOnce()) {
        let chosen = self.state.borrow().frame.as_ref().map(|f| f.chosen.clone()).unwrap_or_default();
        if adding && chosen.contains(&choice) {
            return self.choose(|c| c.retain(|c| *c != choice));
        }
        lay();
        let last = chosen.last().copied().filter(|_| adding);
        self.choose(|c| *c = last.into_iter().chain([choice]).collect());
    }

    /// The states chosen as `change` leaves them, Compare with them: on as two are chosen, off as two no longer are.
    pub(in crate::app) fn choose(self: &Rc<Self>, change: impl FnOnce(&mut Vec<Choice>)) {
        let split = {
            let mut s = self.state.borrow_mut();
            let Some(f) = s.frame.as_mut() else { return };
            let was = f.chosen.len() == 2;
            change(&mut f.chosen);
            let now = f.chosen.len() == 2;
            // A before other than the one rendered: the next render asks for it.
            f.requests.requested_live = None;
            match (was, now, f.compare.split) {
                (_, true, None) => Some(Some(0.5)),
                (true, false, Some(_)) => Some(None),
                _ => None,
            }
        };
        if let Some(split) = split {
            if let Some(f) = self.state.borrow_mut().frame.as_mut() {
                f.compare.split = split;
            }
            self.show_split(split);
        }
        self.publish_versions();
        self.publish_history();
        self.request_render();
    }
}

#[cfg(test)]
mod tests {
    use super::letters;

    #[test]
    fn a_version_reads_its_initial_and_number_else_its_first_three_letters() {
        assert_eq!((letters("Version 2"), letters("Version 12"), letters("Warm")), ("V2".into(), "V12".into(), "War".into()));
        // Twin: a name that is a number alone keeps its first three digits.
        assert_eq!(letters("2024"), "202");
    }
}
