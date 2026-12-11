//! A block's reset key over frames shown together: it also shows while a frame beside the open one stands off the
//! block's rest by the panel's own rule where its reset reaches it, read again once those frames, the roll or rules move.

use crate::studio::Studio;
use oni_core::auto::Modes;
use oni_library::roll_membership::RollKey;
use oni_params::rest::Unread;
use oni_params::{Prefs, Tab};
use oni_settings::PipelineSettings;
use std::collections::HashMap;

/// The blocks whose reset would move a frame beside, and what they were read on.
#[derive(Default)]
pub struct Beside {
    read: Option<(u64, Option<RollKey>, Prefs, Modes)>,
    blocks: HashMap<&'static str, bool>,
}

impl Studio {
    /// Whether the block's Reset key shows: a parameter of it the photo shows stands off its rest, or a frame beside does.
    pub(crate) fn block_off(&self, tab: Tab, name: &'static str) -> bool {
        let (s, prefs) = (self.settings(), self.prefs);
        oni_params::in_block(tab, name).any(|p| (p.shown)(s, prefs) && super::moved(p, s)) || self.beside_moved(tab, name)
    }

    /// The blocks of the tab shown whose Reset key shows, as a scripted run reads them.
    pub(crate) fn resets_shown(&self) -> Vec<&'static str> {
        let tab = self.editor.tab;
        oni_params::blocks(tab).into_iter().filter(|b| self.block_off(tab, b)).collect()
    }

    /// Whether the block's reset would move a frame shown beside the open one; none while it stands alone.
    fn beside_moved(&self, tab: Tab, name: &'static str) -> bool {
        if !self.together() {
            return false;
        }
        let (prefs, read) = (self.prefs, (self.store.together_generation(), self.store.roll_key(), self.prefs, Modes::current()));
        let mut beside = self.editor.beside.borrow_mut();
        if beside.read.as_ref() != Some(&read) {
            *beside = Beside { read: Some(read), blocks: HashMap::new() };
        }
        let off = |s: &PipelineSettings| oni_params::in_block(tab, name).any(|p| (p.shown)(s, prefs) && super::moved(p, s));
        let rests = || self.store.together_moved_by(&crate::editor::reset::block_rest(tab, name, prefs, Unread), off);
        *beside.blocks.entry(name).or_insert_with(rests)
    }
}
