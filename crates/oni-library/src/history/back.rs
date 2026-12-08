//! A photo's edits as its history bar shows them, and a step that lays photos back on an earlier one: the undo history
//! stays one line for the whole session, each photo reading its own edits off it.

use super::{Entry, History, Settings, Step};

/// A photo's edits in the order they were taken, the steps that wrote its settings; the first `standing` stand, the
/// state shown following the last of them, those after it greyed until a new edit of the photo drops them.
#[derive(Debug, Clone)]
pub struct Shown<'a> {
    pub steps: Vec<Entry<'a>>,
    pub standing: usize,
}

impl History {
    /// The step bearing `mark`, while the history holds it.
    pub fn step(&self, mark: u64) -> Option<&Step> {
        self.kept.iter().position(|k| k.mark == mark).map(|at| &self.steps[at])
    }

    /// Records photos laid back on the state step `mark` left them in, already applied; a photo it left as it was is
    /// dropped, and one that changed none opens no step.
    pub fn record_back(&mut self, before: &Settings, after: &Settings, label: &str, mark: u64) {
        self.record_with(before, after, label, None, None, Some(mark));
    }

    /// `path`'s edits among the steps done: a step laying it back on one of them stands it there and is no edit of its
    /// own; a step laying it back on one it no longer lists counts as an edit.
    pub fn shown(&self, path: &str) -> Shown<'_> {
        let mut shown = Shown { steps: Vec::new(), standing: 0 };
        let done = self.steps[..self.cursor].iter().zip(&self.kept[..self.cursor]);
        for (step, kept) in done.filter(|(step, _)| step.after.contains_key(path)) {
            if let Some(at) = step.back_to.and_then(|mark| shown.steps.iter().position(|e| e.mark == mark)) {
                shown.standing = at + 1;
                continue;
            }
            shown.steps.truncate(shown.standing);
            shown.steps.push(Entry { mark: kept.mark, when: kept.when, step });
            shown.standing = shown.steps.len();
        }
        shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oni_settings::PipelineSettings;

    fn at(stops: f32) -> PipelineSettings {
        let mut s = PipelineSettings::default();
        s.vignette.stops = stops;
        s
    }

    fn on(paths: &[&str], s: &PipelineSettings) -> Settings {
        paths.iter().map(|p| (p.to_string(), s.clone())).collect()
    }

    /// The vignette each listed step left `path` at, and how many stand.
    fn read(history: &History, path: &str) -> (Vec<f32>, usize) {
        let shown = history.shown(path);
        (shown.steps.iter().map(|e| e.step.after[path].vignette.stops).collect(), shown.standing)
    }

    #[test]
    fn a_step_laid_back_stands_its_photos_there_until_a_new_edit_drops_the_ones_after() {
        let mut h = History::default();
        h.record(&on(&["/a"], &at(0.0)), &on(&["/a"], &at(0.1)), "One", None);
        h.record(&on(&["/a", "/b"], &at(0.1)), &on(&["/a", "/b"], &at(0.2)), "Two", None);
        h.record(&on(&["/a"], &at(0.2)), &on(&["/a"], &at(0.3)), "Three", None);
        h.record(&on(&["/b"], &at(0.2)), &on(&["/b"], &at(0.4)), "B alone", None);
        assert_eq!(read(&h, "/a"), (vec![0.1, 0.2, 0.3], 3));
        // Twin: a step of /b alone is none of /a's.
        assert_eq!(read(&h, "/b"), (vec![0.2, 0.4], 2));

        let two = h.shown("/a").steps[1].mark;
        let state = h.step(two).unwrap().after.clone();
        h.record_back(&Settings::from([("/a".to_owned(), at(0.3)), ("/b".to_owned(), at(0.4))]), &state, "Back to Two", two);
        assert_eq!(read(&h, "/a"), (vec![0.1, 0.2, 0.3], 2), "/a stands on Two, Three greyed");
        assert_eq!(read(&h, "/b"), (vec![0.2, 0.4], 1), "/b stands on Two too");

        // A step greyed is reached again by laying back on it.
        let three = h.shown("/a").steps[2].mark;
        h.record_back(&on(&["/a"], &at(0.2)), &on(&["/a"], &at(0.3)), "Back to Three", three);
        assert_eq!(read(&h, "/a"), (vec![0.1, 0.2, 0.3], 3));

        // Back on One, a new edit drops what stood greyed after it; /b keeps its own.
        let one = h.shown("/a").steps[0].mark;
        h.record_back(&on(&["/a"], &at(0.3)), &on(&["/a"], &at(0.1)), "Back to One", one);
        h.record(&on(&["/a"], &at(0.1)), &on(&["/a"], &at(0.5)), "Five", None);
        assert_eq!(read(&h, "/a"), (vec![0.1, 0.5], 2));
        assert_eq!(read(&h, "/b"), (vec![0.2, 0.4], 1));

        // An undo takes the new edit back, and the greyed steps with their standing return.
        h.undo();
        assert_eq!(read(&h, "/a"), (vec![0.1, 0.2, 0.3], 1));
    }

    #[test]
    fn a_step_laid_back_on_one_the_photo_never_listed_is_an_edit_of_its_own() {
        let mut h = History::default();
        h.record(&on(&["/a"], &at(0.0)), &on(&["/a"], &at(0.1)), "One", None);
        h.record_back(&on(&["/a"], &at(0.1)), &on(&["/a"], &at(0.2)), "Back to elsewhere", 999);
        assert_eq!(read(&h, "/a"), (vec![0.1, 0.2], 2));
        assert!(h.step(999).is_none() && h.step(h.shown("/a").steps[0].mark).is_some());
    }
}
