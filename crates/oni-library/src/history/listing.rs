//! The history as a list shows it for one photo: the steps that touched it in the order they were taken, where the
//! state shown stands among them, and the walk of undos or redos that reaches any of them.

use super::{History, Step};
use oni_settings::fields::FieldSet;
use std::collections::BTreeSet;
use std::time::SystemTime;

/// One step as a list shows it: the mark a walk to it names, when it was laid, and the step itself, its gesture's
/// name (an edit has none), its photos and its settings.
#[derive(Debug, Clone, Copy)]
pub struct Entry<'a> {
    pub mark: u64,
    pub when: SystemTime,
    pub step: &'a Step,
}

/// A photo's steps in the order they were taken, undone ones included: the first `done` stand done, the state shown
/// following the last of them, none done the state before them all; those after are the redo's to reach.
#[derive(Debug, Clone)]
pub struct Listing<'a> {
    pub steps: Vec<Entry<'a>>,
    pub done: usize,
}

impl Step {
    /// Every photo the step writes, marks or moves, at either end of a move; a project's members
    /// change no photo.
    pub fn paths(&self) -> BTreeSet<String> {
        let mut out: BTreeSet<String> = self.before.keys().chain(self.after.keys()).cloned().collect();
        out.extend(self.trash.iter().flat_map(|t| t.paths.iter().cloned()));
        out.extend(self.medals.iter().flat_map(|m| m.before.keys().cloned()));
        out.extend(self.disk.iter().flat_map(|d| d.moves.iter().flat_map(|m| [m.from.clone(), m.to.clone()])));
        out
    }

    /// Whether `paths` holds `path`, read without gathering them: a roll's step names thousands.
    pub fn touches(&self, path: &str) -> bool {
        self.before.contains_key(path)
            || self.after.contains_key(path)
            || self.trash.as_ref().is_some_and(|t| t.paths.contains(path))
            || self.medals.as_ref().is_some_and(|m| m.before.contains_key(path))
            || self.disk.as_ref().is_some_and(|d| d.moves.iter().any(|m| m.from == path || m.to == path))
    }

    /// The settings' fields the step moved on any of its photos; none for a move, a mark, a medal or a project's members.
    pub fn fields(&self) -> FieldSet {
        let moved = self.before.iter().filter_map(|(path, was)| Some(FieldSet::between(was, self.after.get(path)?)));
        moved.fold(FieldSet::EMPTY, FieldSet::union)
    }
}

impl History {
    /// Bumped by every change of the steps or of the state shown among them: what a list binds to.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The steps that touched `path`, in order, and how many of them the state shown follows.
    pub fn of(&self, path: &str) -> Listing<'_> {
        let mut listing = Listing { steps: Vec::new(), done: 0 };
        for (at, (step, kept)) in self.steps.iter().zip(&self.kept).enumerate().filter(|(_, (step, _))| step.touches(path)) {
            listing.steps.push(Entry { mark: kept.mark, when: kept.when, step });
            listing.done += usize::from(at < self.cursor);
        }
        listing
    }

    /// The undos, counted below zero, or the redos that lead from the state shown to the one just after step `mark`;
    /// none where the history no longer holds it.
    pub fn walk_to(&self, mark: u64) -> Option<isize> {
        let at = self.kept.iter().position(|k| k.mark == mark)?;
        Some((at + 1) as isize - self.cursor as isize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::{Disk, Medals, Move, Settings, Trash};
    use oni_settings::{Medal, PipelineSettings};
    use std::collections::BTreeMap;

    #[test]
    fn a_step_touches_every_photo_it_names_and_no_other() {
        let mut edited = PipelineSettings::default();
        edited.vignette.stops = 0.5;
        let one = |p: &str, s: &PipelineSettings| Settings::from([(p.to_owned(), s.clone())]);
        let steps = [
            Step { before: one("/a", &PipelineSettings::default()), after: one("/a", &edited), ..Step::default() },
            Step { trash: Some(Trash { paths: BTreeSet::from(["/b".to_owned()]), marked: true }), ..Step::default() },
            Step { medals: Some(Medals { before: BTreeMap::from([("/c".to_owned(), Medal::None)]), after: Medal::Gold }), ..Step::default() },
            Step { disk: Some(Disk { moves: vec![Move { from: "/d".into(), to: "/r/d".into() }], ..Disk::default() }), ..Step::default() },
        ];
        let photos = ["/a", "/b", "/c", "/d", "/r/d", "/r"];
        for step in &steps {
            let named = step.paths();
            assert_eq!(photos.map(|p| step.touches(p)), photos.map(|p| named.contains(p)), "{step:?}");
        }
        assert_eq!(steps[0].fields().iter().map(|f| f.name()).collect::<Vec<_>>(), ["vignette"]);
        // Twins: a folder holding a moved photo is not that photo, and a step with no settings moved no field.
        assert!(!steps[3].touches("/r") && steps[3].touches("/r/d"));
        assert!(steps[1..].iter().all(|s| s.fields().is_empty()));
    }
}
