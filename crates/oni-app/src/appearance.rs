//! The interface's appearance, Settings' choice: the dark one, the light one in the website's art direction, or the
//! system's. The system's own parts around the app wear it too: title bars, menus, panels, alerts.
use slint::{ComponentHandle, Global};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use crate::DS;
use crate::preferences::{self, Preferences};

/// The appearances Settings offers, in its tabs' order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appearance {
    Light,
    Dark,
    System,
}

impl Appearance {
    pub const ALL: [Appearance; 3] = [Appearance::Light, Appearance::Dark, Appearance::System];

    /// The word the preferences keep.
    pub fn key(self) -> &'static str {
        match self {
            Appearance::Light => "light",
            Appearance::Dark => "dark",
            Appearance::System => "system",
        }
    }

    /// The appearance kept, ONI's dark one for none.
    pub fn kept(preferences: &Preferences) -> Appearance {
        let key = preferences.string(preferences::APPEARANCE);
        Self::ALL.into_iter().find(|a| Some(a.key()) == key).unwrap_or(Appearance::Dark)
    }
}

static CHOSEN: AtomicUsize = AtomicUsize::new(1);
static SYSTEM_LIGHT: AtomicBool = AtomicBool::new(false);

/// Lays its window again, and answers whether the window still stands.
type Relay = Box<dyn Fn() -> bool>;

thread_local! {
    /// Each window laid, once at its making: a change reaches them all.
    static LAID: RefCell<Vec<Relay>> = RefCell::default();
}

/// Settings' appearance.
pub fn chosen() -> Appearance {
    Appearance::ALL[CHOSEN.load(Ordering::Relaxed)]
}

/// The interface's light or dark as laid, none where it follows the system's. `ONI_APPEARANCE=light` lays the light
/// one and any other value the dark one, whatever Settings chose, for captures.
fn pinned() -> Option<bool> {
    let forced = std::env::var("ONI_APPEARANCE").ok().map(|v| v == "light");
    forced.or(match chosen() {
        Appearance::Light => Some(true),
        Appearance::Dark => Some(false),
        Appearance::System => None,
    })
}

/// Whether the interface is light now.
pub fn light() -> bool {
    pinned().unwrap_or_else(|| SYSTEM_LIGHT.load(Ordering::Relaxed))
}

/// Makes `appearance` the app's, before any window when the launch reads it, and lays it on every window open.
pub fn choose(appearance: Appearance) {
    CHOSEN.store(Appearance::ALL.iter().position(|a| *a == appearance).unwrap_or(1), Ordering::Relaxed);
    relay();
}

/// The system's appearance as a window reads it: laid on every window while the interface follows it.
pub fn system_changed(light: bool) {
    if pinned().is_none() && SYSTEM_LIGHT.swap(light, Ordering::Relaxed) != light {
        relay();
    }
}

fn relay() {
    LAID.with_borrow_mut(|laid| laid.retain(|relay| relay()));
}

/// Lays the appearance on a window just made, before it first shows as each window holds its own design system, and
/// the system's frame around it; the window then takes every change. A window is born in its frame (`chrome::attributes`).
pub fn lay<C>(window: &C)
where
    C: ComponentHandle + 'static,
    for<'a> DS<'a>: Global<'a, C>,
{
    laid(window);
    let weak = window.as_weak();
    LAID.with_borrow_mut(|l| l.push(Box::new(move || weak.upgrade().inspect(laid).is_some())));
}

fn laid<C>(window: &C)
where
    C: ComponentHandle,
    for<'a> DS<'a>: Global<'a, C>,
{
    let pinned = pinned();
    crate::chrome::appearance(window.window(), pinned);
    if pinned.is_none() {
        SYSTEM_LIGHT.store(crate::chrome::system_light(window.window()), Ordering::Relaxed);
    }
    window.global::<DS>().set_light(light());
}

/// The frame a window is born in: its appearance pinned, none to follow the system's.
pub fn framed() -> Option<bool> {
    pinned()
}
