//! The interface's appearance, Settings' choice: the dark one, the light one in the website's art direction, or the
//! system's; and the system's own parts around the app (title bars, menus, panels, alerts) laid in it.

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

    /// Light or dark as this appearance pins it, none where it follows the system's.
    pub fn pinned(self) -> Option<bool> {
        match self {
            Appearance::Light => Some(true),
            Appearance::Dark => Some(false),
            Appearance::System => None,
        }
    }
}

/// `NSApp.appearance`, Aqua or Dark Aqua, named, nil for the system's: `NSAppearance`'s typed binding sits in an
/// AppKit feature the rest of the app never needs. Every window, menu, panel and alert without its own takes it.
#[cfg(target_os = "macos")]
pub fn frame(light: Option<bool>) {
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_foundation::NSString;
    let Some(mtm) = objc2::MainThreadMarker::new() else { return };
    let app = objc2_app_kit::NSApplication::sharedApplication(mtm);
    // SAFETY: AppKit's class method and NSApplication's property since macOS 10.14, on the main thread;
    // an appearance AppKit does not know is nil, which leaves the system's.
    unsafe {
        let named: Option<Retained<AnyObject>> = match light {
            Some(light) => {
                let name = NSString::from_str(if light { "NSAppearanceNameAqua" } else { "NSAppearanceNameDarkAqua" });
                objc2::msg_send![objc2::class!(NSAppearance), appearanceNamed: &*name]
            }
            None => None,
        };
        let _: () = objc2::msg_send![&*app, setAppearance: named.as_deref()];
    }
}

/// Windows lays its frame per window, where the window is made.
#[cfg(not(target_os = "macos"))]
pub fn frame(_: Option<bool>) {}
