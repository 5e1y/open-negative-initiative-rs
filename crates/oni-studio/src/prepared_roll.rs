//! The Roll tab's Prepared Roll block, as the app shows it: how many photos the open photo's roll reaches, those of its
//! folder left out of its Prepare, and the key that gives them the roll's preparation and settings.

use crate::ds::{self, Told};
use crate::studio::Studio;
use crate::theme;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, prelude::*};
use crate::theme::px;
use oni_i18n::tr;

/// The open photo's roll: the photos prepared with it, and those of its folder that were not.
#[derive(Default)]
pub struct Scope {
    pub measured: usize,
    pub unmeasured: Vec<String>,
}

impl Studio {
    /// The scope read again: on each opening and after the roll takes photos in.
    pub fn read_scope(&mut self) {
        let Some(id) = self.settings().roll_reference.as_ref().map(|r| r.id) else { return self.roll = None };
        let members = self.store.measured_with(id);
        let unmeasured = self.paths.iter().filter(|p| !members.contains(*p)).cloned().collect();
        self.roll = Some(Scope { measured: members.len(), unmeasured });
    }

    /// The photos of the folder left out, given the roll's preparation and settings as one step, their own look kept.
    pub fn join_roll(&mut self, cx: &mut Context<Self>) {
        let Some(paths) = self.roll.as_ref().map(|s| s.unmeasured.clone()).filter(|p| !p.is_empty()) else { return };
        self.store.join_roll(&paths);
        self.flush(cx);
        self.unprepared = crate::preparing::unprepared(&self.paths);
        paths.iter().for_each(|p| self.drawer.ask(p));
        self.read_scope();
        cx.notify();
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
                let key = ds::segment("prepare-alone", tr("Prepare the Roll…"), true);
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
                let key = ds::segment("join-roll", tr(if n == 1 { oni_i18n::marked("Include It") } else { oni_i18n::marked("Include Them") }), true);
                let key = key.told(tr("Gives the photos left out this roll's preparation and settings, their own look kept."));
                let moved = ds::segment("roll-moved", tr("Move into a New Roll…"), true).told(tr("Moves the photos prepared with this roll into a roll folder of their own."));
                let moved = moved.on_click(cx.listener(|this, _e, window, cx| this.ask_roll_moved(window, cx)));
                body = body.child(ds::note(said, true).into_any_element()).child(key.on_click(cx.listener(|this, _e, _w, cx| this.join_roll(cx)))).child(moved);
            }
        }
        Some(self.own_block(oni_i18n::marked("Prepared Roll"), None, body, cx))
    }
}
