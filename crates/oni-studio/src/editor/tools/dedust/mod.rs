//! De-dust, a pane opened from its key in the bar: Automatic finds the specks and removes them, Dust & Scratches holds
//! the brush and the corrections laid as tiles of the dust each covers; Done keeps them, Cancel puts back those it opened on.

pub mod auto;
pub mod brush;
pub mod corrections;
pub mod marks;
pub mod reminders;
pub mod tiles;

use crate::ds::theme::{self, px};
use crate::editor::disc::Disc;
use crate::studio::Studio;
use gpui::{Context, Div, div, prelude::*};
use oni_settings::id::Id;
use std::cell::RefCell;
use std::collections::HashMap;

/// What De-dust keeps of the open photo beside its settings: each correction's number, the one under the hand, and
/// the dust each covers, the last two laid while the pane draws.
#[derive(Default)]
pub struct Dust {
    numbers: RefCell<Numbers>,
    pub hovered: Option<Id>,
    reminders: RefCell<reminders::Kept>,
}

/// Each correction's number on a photo, from one in the order they were laid: a removal leaves the others theirs, and
/// another photo counts from one again.
#[derive(Default)]
struct Numbers {
    path: String,
    by: HashMap<Id, usize>,
    last: usize,
}

impl Numbers {
    /// The number of each of `ids` on the photo at `path`, one never seen taking the next.
    fn of(&mut self, path: &str, ids: impl IntoIterator<Item = Id>) -> Vec<usize> {
        if self.path != path {
            *self = Numbers { path: path.to_string(), ..Numbers::default() };
        }
        let (by, last) = (&mut self.by, &mut self.last);
        ids.into_iter().map(|id| *by.entry(id).or_insert_with(|| { *last += 1; *last })).collect()
    }
}

impl Studio {
    pub fn dedust_pane(&self, cx: &Context<Self>) -> Div {
        let auto = self.own_block(oni_i18n::marked("Automatic"), "de-dust", None, self.finder_block(cx), cx);
        let dust = div().flex().flex_col().gap(px(theme::SPACE_SM)).child(self.disc_row(Disc::Brush, cx)).children(self.dust_tiles(cx));
        div().flex().flex_col().child(auto).child(self.own_block(oni_i18n::marked("Dust & Scratches"), "de-dust", None, dust, cx))
    }

    /// The number of each correction of the open photo, in the order the photo holds them.
    pub fn dust_numbers(&self) -> Vec<usize> {
        self.editor.dust.numbers.borrow_mut().of(self.path(), self.settings().corrections.iter().map(|c| c.id))
    }

    /// Where correction `id`'s patch was copied from, and whether its search fell back, once made this session.
    pub fn copied(&self, id: Id) -> Option<crate::editor::canvas::Copied> {
        self.renderer.patched.lock().ok()?.get(&id).copied()
    }

    /// Whether every correction's tile shows the dust it covers.
    pub fn dust_drawn(&self) -> bool {
        self.settings().corrections.iter().filter(|k| !k.stroke.is_empty()).all(|k| self.editor.dust.reminder(k.id).is_some())
    }

    /// What a check reads of the corrections: their numbers, the tile under the hand, the tiles whose dust is drawn,
    /// those whose patch is coming or fell back, and the marks the canvas shows, the hovered one's source with them.
    pub fn dust_state(&self, cx: &Context<Self>) -> serde_json::Value {
        let ids: Vec<Id> = self.settings().corrections.iter().map(|k| k.id).collect();
        let hovered = self.editor.dust.hovered.and_then(|h| ids.iter().position(|i| *i == h));
        let drawn = ids.iter().filter(|i| self.editor.dust.reminder(**i).is_some()).count();
        let (marks, sources) = (self.correction_marks(cx).len() / 2, self.source_marks(cx).len());
        let fallback: Vec<usize> = (0..ids.len()).filter(|&at| self.copied(ids[at]).is_some_and(|k| k.fallback)).collect();
        let made = ids.iter().filter(|i| self.copied(**i).is_some()).count();
        serde_json::json!({ "numbers": self.dust_numbers(), "hovered": hovered, "drawn": drawn, "pending": self.dust_pending(), "marks": marks,
            "made": made, "fallback": fallback, "sources": sources })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_correction_keeps_its_number_as_another_goes_and_another_photo_counts_from_one() {
        let ids: Vec<Id> = (0..4).map(|_| Id::new()).collect();
        let mut n = Numbers::default();
        assert_eq!(n.of("a", ids[..3].iter().copied()), [1, 2, 3]);
        // The second removed: the third keeps its 3, and the next laid takes 4.
        let after = n.of("a", [ids[0], ids[2], ids[3]]);
        assert_eq!(after, [1, 3, 4]);
        let by_row: Vec<usize> = (1..=3).collect();
        assert_ne!(after, by_row, "twin: numbered by its row, the third would read 2 once the second goes");
        assert_eq!(n.of("b", [ids[3]]), [1]);
        assert_ne!(n.of("b", [ids[3]]), [4], "twin: another photo counting on would read 4");
    }
}
