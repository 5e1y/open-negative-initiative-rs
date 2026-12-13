//! Reset: the photo back to its imported state, or one block's sliders back to their rests, each automation laying
//! what it keeps for the photo; one step either way.

use crate::editor::reader::Reader;
use crate::studio::Studio;
use gpui::Context;
use oni_core::{Command, Each};
use oni_params::{Eyes, Prefs, Tab, rest};

impl Studio {
    /// The open photo and each frame shown with it back to its imported state, each read off its own settings and the
    /// readings kept for it.
    pub fn reset_photo(&mut self, cx: &mut Context<Self>) {
        self.command(Command::Each(Each::new(|path, s| rest::photo(&Reader, path, s))), cx);
    }

    /// The block back to its rests on the open photo and on each frame shown with it, each read off its own settings
    /// and the readings kept for it, never on the open photo's values.
    pub fn reset_block(&mut self, tab: Tab, name: &str, cx: &mut Context<Self>) {
        self.command(Command::Each(block_rest(tab, name, self.prefs, Reader)), cx);
    }
}

/// The block at rest on each frame it lands on, what `eyes` keep for that frame's own photo laid.
pub fn block_rest(tab: Tab, name: &str, prefs: Prefs, eyes: impl Eyes + Send + Sync + 'static) -> Each {
    let name = name.to_string();
    Each::new(move |path, s| rest::block(tab, &name, prefs, &eyes, path, s))
}
