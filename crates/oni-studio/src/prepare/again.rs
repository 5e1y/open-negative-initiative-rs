//! Prepare the Roll…, from the menu or the editor's Prepared Roll block: the roll's choices read again off its first
//! frame and its draft, then gone on at once to its window or, digital, written.

use crate::studio::Studio;
use gpui::Context;

impl Studio {
    /// The gallery's column on the roll the selection or the open photo brings; leaving it opens the editor again
    /// where it was asked from there.
    pub fn prepare_again(&mut self, cx: &mut Context<Self>) {
        if self.prepare.busy() || self.prepare.placing.is_some() {
            return cx.notify();
        }
        // Read again, as the editor may have moved the first frame since the roll was reached.
        self.prepare.on = None;
        self.prepare_on_roll(cx);
        self.prepare.from_editor = self.editing;
        self.back(cx);
        self.prepare.asked = true;
        self.prepare_roll(cx);
    }

    /// The film step's PREPARE ROLL: the window step entered from where the press was, an editor it leaves opening again
    /// once that step is left; on the window step, its measure.
    pub fn prepare_pressed(&mut self, cx: &mut Context<Self>) {
        self.prepare_on_roll(cx);
        if self.prepare.placing.is_none() && !self.prepare.busy() {
            self.prepare.from_editor = self.editing;
        }
        self.prepare_roll(cx);
    }
}
