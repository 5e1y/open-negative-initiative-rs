//! A block's reset key over the photos shown: it shows while any of them stands off the block's rest by the panel's own
//! rule, read again once those photos, their settings or the rules move.

use crate::studio::Studio;
use oni_core::auto::Modes;
use oni_params::{Prefs, Tab};
use std::collections::HashMap;

/// The blocks whose reset would move a photo shown, and what they were read on.
#[derive(Default)]
pub struct Beside {
    read: Option<(u64, Prefs, Modes)>,
    blocks: HashMap<&'static str, bool>,
}

impl Studio {
    /// Whether the block's Reset key shows: a photo shown stands off what the reset would write on it; never on a
    /// block that holds none.
    pub(crate) fn block_off(&self, tab: Tab, name: &'static str) -> bool {
        let held = !oni_params::UNRESET.contains(&name);
        held && self.off_rest(tab, name)
    }

    /// The blocks of the tab shown whose Reset key shows, as a scripted run reads them.
    pub(crate) fn resets_shown(&self) -> Vec<&'static str> {
        let tab = self.editor.tab;
        oni_params::blocks(tab).into_iter().filter(|b| self.block_off(tab, b)).collect()
    }

    /// Whether a photo shown stands off the block's rest, read once each time the photos or their settings move.
    fn off_rest(&self, tab: Tab, name: &'static str) -> bool {
        let (prefs, read) = (self.prefs, (self.store.revision(), self.prefs, Modes::current()));
        let mut beside = self.editor.beside.borrow_mut();
        if beside.read.as_ref() != Some(&read) {
            *beside = Beside { read: Some(read), blocks: HashMap::new() };
        }
        let off = || self.store.lives().into_iter().any(|s| oni_params::rest::off(tab, name, prefs, s));
        *beside.blocks.entry(name).or_insert_with(off)
    }
}
