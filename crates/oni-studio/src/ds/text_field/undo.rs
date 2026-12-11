//! A field's undo: the text's earlier and later states for ⌘Z and ⌘⇧Z, a run of typing one step.

use std::ops::Range;

#[derive(Default)]
pub struct Steps {
    back: Vec<(String, Range<usize>)>,
    ahead: Vec<(String, Range<usize>)>,
    typed_to: Option<usize>,
}

impl Steps {
    /// `range` of `text` about to become `new`, the selection `selected`: kept unless it carries on the typing before it.
    pub fn record(&mut self, text: &str, selected: &Range<usize>, range: &Range<usize>, new: &str) {
        if !range.is_empty() || new.is_empty() || self.typed_to != Some(range.start) {
            self.back.push((text.to_string(), selected.clone()));
        }
        self.ahead.clear();
        self.typed_to = (!new.is_empty()).then(|| range.start + new.len());
    }

    /// The state before the last step (`back`) or after the one undone, the state left kept the other way.
    pub fn take(&mut self, back: bool, text: String, selected: Range<usize>) -> Option<(String, Range<usize>)> {
        let (from, to) = if back { (&mut self.back, &mut self.ahead) } else { (&mut self.ahead, &mut self.back) };
        let went = from.pop()?;
        to.push((text, selected));
        self.typed_to = None;
        Some(went)
    }
}
