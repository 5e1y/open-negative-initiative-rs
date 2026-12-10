//! The appearance, as the app's: Settings' light, dark or the system's, the palette `theme::c` lays and the frame
//! AppKit draws around the window; `ONI_APPEARANCE=light` lays the light one, any other value the dark one, for captures.

use crate::studio::Studio;
use gpui::{Context, Window, WindowAppearance};
use oni_engine::appearance::{self as frame, Appearance};
use oni_engine::preferences::{self as keys, Preferences};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

static CHOSEN: AtomicUsize = AtomicUsize::new(1);
static SYSTEM_LIGHT: AtomicBool = AtomicBool::new(false);

pub fn chosen() -> Appearance {
    Appearance::ALL[CHOSEN.load(Ordering::Relaxed)]
}

/// The environment is read once: `theme::c` asks for every colour of every frame.
fn pinned() -> Option<bool> {
    static ASKED: OnceLock<Option<bool>> = OnceLock::new();
    ASKED.get_or_init(|| std::env::var("ONI_APPEARANCE").ok().map(|v| v == "light")).or(chosen().pinned())
}

/// Whether the interface is light now.
pub fn light() -> bool {
    pinned().unwrap_or_else(|| SYSTEM_LIGHT.load(Ordering::Relaxed))
}

fn choose(appearance: Appearance) {
    CHOSEN.store(Appearance::ALL.iter().position(|a| *a == appearance).unwrap_or(1), Ordering::Relaxed);
    frame::frame(pinned());
}

fn system_light(window: &Window) -> bool {
    matches!(window.appearance(), WindowAppearance::Light | WindowAppearance::VibrantLight)
}

impl Studio {
    /// The kept appearance laid before the first frame, then the system's followed while Settings asks.
    pub fn lay_appearance(&mut self, prefs: &Preferences, window: &mut Window, cx: &mut Context<Self>) {
        choose(Appearance::kept(prefs));
        SYSTEM_LIGHT.store(system_light(window), Ordering::Relaxed);
        cx.observe_window_appearance(window, |this, window, cx| {
            let light = system_light(window);
            if SYSTEM_LIGHT.swap(light, Ordering::Relaxed) != light && pinned().is_none() {
                this.relaid(cx);
            }
        })
        .detach();
    }

    pub fn pick_appearance(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(appearance) = Appearance::ALL.get(i).copied() else { return };
        let _ = Preferences::load(&self.support).set(keys::APPEARANCE, appearance.key().into());
        choose(appearance);
        self.relaid(cx);
    }

    /// Every view drawn again in the palette, the canvas's ground with it.
    fn relaid(&mut self, cx: &mut Context<Self>) {
        self.offer();
        cx.refresh_windows();
    }
}
