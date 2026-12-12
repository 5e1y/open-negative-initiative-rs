//! The Roll tab's Prepared Roll block: how many photos the open photo's roll reaches, those of its folder its Prepare
//! left out, and the keys that give them the roll's preparation or move the roll into a folder of its own.

use crate::ds::theme::{self, px};
use crate::ds::{self, Told};
use crate::studio::Studio;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, prelude::*};
use oni_i18n::tr;
use oni_library::paths;
use std::collections::BTreeSet;

/// The open photo's roll: the photos prepared with it, and those of its folder that were not.
#[derive(Default)]
pub struct Scope {
    pub measured: usize,
    pub unmeasured: Vec<String>,
}

/// The photos of `open`'s folder its roll's Prepare left out: among `listed`, those `waiting` on a Prepare (their
/// indices), out of the ONI Trash; a photo prepared with another roll is that roll's.
pub fn left_out(listed: &[String], open: &str, waiting: &BTreeSet<usize>, trashed: &BTreeSet<String>) -> Vec<String> {
    let folder = paths::parent(open);
    let beside = |p: &&String| p.as_str() != open && paths::parent(p) == folder && !trashed.contains(*p);
    waiting.iter().filter_map(|&i| listed.get(i)).filter(beside).cloned().collect()
}

impl Studio {
    /// The scope read again: on each opening, at the press that includes them and once they are in.
    pub fn read_scope(&mut self) {
        let Some(id) = self.settings().roll_reference.as_ref().map(|r| r.id) else { return self.roll = None };
        let measured = self.store.measured_with(id).len();
        let unmeasured = left_out(&self.paths, self.path(), &self.prepare.unprepared, &self.gallery.trashed);
        self.roll = Some(Scope { measured, unmeasured });
    }

    /// The photos of the folder left out, read again at the press, given the roll's preparation and settings as one
    /// step, their own look kept, written off the interface thread.
    pub fn join_roll(&mut self, cx: &mut Context<Self>) {
        self.read_scope();
        let Some(paths) = self.roll.as_ref().map(|s| s.unmeasured.clone()).filter(|p| !p.is_empty()) else { return };
        if self.busy_said(tr("Something Went Wrong")) {
            return cx.notify();
        }
        self.store.defer_rewrites(true);
        self.store.join_roll(&paths);
        self.store.defer_rewrites(false);
        let Some(deferred) = self.store.parked() else { return self.joined(cx) };
        self.on_disk((tr("Writing…").to_string(), paths), move || deferred.run(), |this, done, cx| {
            this.store.land_rewrite(done);
            this.joined(cx);
        }, cx);
    }

    /// The roll's step landed: the photos it reached drawn again, the photos waiting on a Prepare and the scope read again.
    fn joined(&mut self, cx: &mut Context<Self>) {
        self.unprepared_read();
        self.read_scope();
        self.pasted(cx);
    }

    pub fn prepared_block(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let s = self.settings();
        if s.mode.is_digital() {
            return None;
        }
        let mut body = div().flex().flex_col().gap(px(theme::SPACE_SM));
        match &self.roll {
            None => {
                if !s.mode.is_slide() {
                    body = body.child(ds::note(tr("This photo was never prepared with its roll, so these settings act on it alone.").to_string(), false).into_any_element());
                }
                let key = ds::flat("prepare-alone", None, tr("Prepare the Roll…"), false, true);
                body = body.child(key.on_click(cx.listener(|this, _e, _w, cx| this.ask_prepare(cx))));
            }
            Some(scope) if scope.unmeasured.is_empty() => {
                let said = match scope.measured {
                    1 => tr("Acts on this photo, the only one of its roll.").to_string(),
                    n => tr("Acts on the {} photos of this roll.").replace("{}", &n.to_string()),
                };
                body = body.child(ds::note(said, false).into_any_element());
            }
            Some(scope) => {
                let n = scope.unmeasured.len();
                let said = match n {
                    1 => tr("1 photo of this roll was left out when it was prepared, so these settings do not reach it.").to_string(),
                    n => tr("{} photos of this roll were left out when it was prepared, so these settings do not reach them.").replace("{}", &n.to_string()),
                };
                let legend = tr(if n == 1 { oni_i18n::marked("Include It") } else { oni_i18n::marked("Include Them") });
                let join = ds::cap("join-roll", None, legend, theme::KEYCAP, true).flex_1();
                let join = join.told(tr("Gives the photos left out this roll's preparation and settings, their own look kept.")).on_click(cx.listener(|this, _e, _w, cx| this.join_roll(cx)));
                let moved = ds::cap("roll-moved", None, tr("Move into a New Roll…"), theme::KEYCAP, true).flex_1();
                let moved = moved.told(tr("Moves the photos prepared with this roll into a roll folder of their own."));
                let moved = moved.on_click(cx.listener(|this, _e, window, cx| this.ask_roll_moved(window, cx)));
                body = body.child(ds::note(said, true).into_any_element()).child(ds::plate([join])).child(ds::plate([moved]));
            }
        }
        Some(self.own_block(oni_i18n::marked("Prepared Roll"), "roll", None, body, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::left_out;
    use std::collections::BTreeSet;

    /// A folder of rolls lists every roll's photos: the open photo's roll counts only its own folder's left out.
    #[test]
    fn the_photos_left_out_are_the_open_photo_s_folder_s_alone() {
        let listed: Vec<String> = ["/S/A/1.tif", "/S/A/2.tif", "/S/A/3.tif", "/S/B/4.tif", "/S/B/5.tif"].map(String::from).to_vec();
        let none = BTreeSet::new();
        // B's photos wait on their own Prepare: none is A's.
        assert_eq!(left_out(&listed, &listed[0], &BTreeSet::from([3, 4]), &none), Vec::<String>::new());
        // Twin: a photo of A's folder never prepared is left out of A, one in the ONI Trash is not.
        let waiting = BTreeSet::from([2, 3, 4]);
        assert_eq!(left_out(&listed, &listed[0], &waiting, &none), vec![listed[2].clone()]);
        assert_eq!(left_out(&listed, &listed[0], &waiting, &BTreeSet::from([listed[2].clone()])), Vec::<String>::new());
    }
}
