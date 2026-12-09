//! The keys' click, as the app's: each key with a face clicks as it goes down and up, muted until the View menu turns it
//! on; the choice is kept with the app's preferences.

use crate::studio::Studio;
use gpui::Context;
use oni_engine::preferences::{self as keys, Preferences};
use std::sync::atomic::{AtomicBool, Ordering};

static MUTED: AtomicBool = AtomicBool::new(true);

pub fn load(prefs: &Preferences) {
    MUTED.store(prefs.bool(keys::SOUND_MUTED).unwrap_or(true), Ordering::Relaxed);
}

pub fn muted() -> bool {
    MUTED.load(Ordering::Relaxed)
}

pub fn press() {
    if !muted() {
        oni_engine::sound::press();
    }
}

pub fn release() {
    if !muted() {
        oni_engine::sound::release();
    }
}

impl Studio {
    pub fn toggle_sound(&mut self, cx: &mut Context<Self>) {
        let muted = !muted();
        MUTED.store(muted, Ordering::Relaxed);
        let _ = Preferences::load(&self.support).set(keys::SOUND_MUTED, muted.into());
        cx.notify();
    }
}
