//! Reset: the photo back to its imported state, or one block's sliders back to their rests, each automation laying
//! what it keeps for the photo; one step either way.

use crate::editor::reader::Reader;
use crate::studio::Studio;
use gpui::Context;
use oni_core::Command;

impl Studio {
    pub fn reset_photo(&mut self, cx: &mut Context<Self>) {
        let next = oni_params::rest::photo(&Reader, self.path(), self.settings());
        self.command(Command::Write(Box::new(next)), cx);
    }

    pub fn reset_block(&mut self, tab: oni_params::Tab, name: &str, cx: &mut Context<Self>) {
        let next = oni_params::rest::block(tab, name, self.prefs, &Reader, self.path(), self.settings());
        self.command(Command::Write(Box::new(next)), cx);
    }
}
