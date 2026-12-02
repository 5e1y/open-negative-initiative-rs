//! The ONI Trash: frames marked in their sidecars, their files untouched.

use super::*;

impl EditorStore {
    /// Before a mark runs off the host's thread: the open frame among `paths` written, and closed
    /// when it goes to the ONI Trash, so no edit lands on it meanwhile; a refused write keeps its edits.
    pub fn mark_begun(&mut self, paths: &[String], date: Option<Date>) {
        if !self.path().is_some_and(|p| paths.iter().any(|t| t == p)) {
            return;
        }
        if date.is_some() {
            self.close();
        } else {
            self.flush();
        }
    }

    /// Once the mark has run: its failures said and one step recorded; the frames marked.
    pub fn mark_landed(&mut self, paths: &[String], outcome: &trash::Outcome, date: Option<Date>) -> usize {
        self.settle_under_way();
        self.took(outcome, date.is_some());
        let frames = paths.iter().filter(|p| outcome.done.contains(p)).count();
        let label = if date.is_some() {
            trn("Move to ONI Trash", "Move {n} Photos to ONI Trash", frames as u64)
        } else {
            trn("Restore {n} Photo", "Restore {n} Photos", frames as u64)
        };
        let marks = Trash { paths: outcome.done.iter().cloned().collect(), marked: date.is_some() };
        self.history.record_trash(marks, &label);
        frames
    }

    /// A step's ONI Trash marks to lay back, the open frame saved first where they mark it: the files and the date.
    pub(super) fn trash_back(&mut self, marks: &Trash, undoing: bool) -> (Vec<String>, Option<Date>) {
        let date = (marks.marked != undoing).then(Date::now);
        let files: Vec<String> = marks.paths.iter().cloned().collect();
        if date.is_some() && self.path().is_some_and(|p| marks.paths.contains(p)) {
            self.flush();
        }
        (files, date)
    }

    pub(super) fn took(&mut self, outcome: &trash::Outcome, marked: bool) {
        if let Some(message) = trash::report(outcome, !marked) {
            self.failure = Some(message);
        }
        if marked && self.path().is_some_and(|p| outcome.done.iter().any(|d| d == p)) {
            self.close();
        }
    }
}

/// The mark itself, every pass of a frame of passes with it: sidecar writes only, safe off the
/// interface's thread.
pub fn mark_run(paths: &[String], date: Option<Date>, mosaic: &dyn Fn(&Path) -> bool) -> trash::Outcome {
    trash::mark(&oni_library::rgb_passes::expanded(paths), date, mosaic)
}
