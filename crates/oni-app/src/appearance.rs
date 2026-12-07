//! The interface's appearance: the dark one, or the light one in the website's art direction. The system's
//! own parts around the app wear it too, pinned whatever the system's: title bars, menus, panels, alerts.
use slint::{ComponentHandle, Global};

use crate::DS;

/// `ONI_APPEARANCE=light` lays the light interface, for captures; anything else, or nothing, the dark one.
pub fn light() -> bool {
    std::env::var("ONI_APPEARANCE").is_ok_and(|v| v == "light")
}

/// Lays the appearance on one window: its design system, laid before it first shows, as each window holds
/// its own, and the system's frame around it. A window is born in `light()`'s frame (`chrome::attributes`).
pub fn lay<C>(window: &C, light: bool)
where
    C: ComponentHandle,
    for<'a> DS<'a>: Global<'a, C>,
{
    window.global::<DS>().set_light(light);
    crate::chrome::appearance(window.window(), light);
}
