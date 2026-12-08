//! `DSWindowChrome`: on macOS the main window's title bar is transparent, untitled and under the
//! content, so the traffic lights sit in the app's own bar; the bar's empty room drags the window.

use slint::winit_030::WinitWindowAccessor;
use slint::winit_030::winit::window::{Window, WindowAttributes};
use std::cell::Cell;
use std::time::Instant;

thread_local! {
    /// Set while the main window is built: the attributes hook sees every window and must chrome one.
    static PENDING: Cell<bool> = const { Cell::new(false) };
    /// The window the one built under `owned` stays above, its system handle.
    static OWNER: Cell<Option<isize>> = const { Cell::new(None) };
}

#[cfg(target_os = "macos")]
pub(crate) use platform::ns_window;

/// The Swift app's icon, which a bare binary has no bundle to carry.
const ICON: &[u8] = include_bytes!("../../oni-ui/ui/icons/app-icon.png");

/// Builds the main window with `build`, so only its winit attributes take the unified bar, keeps every other
/// window out of its tabs and gives the Dock the app's icon.
pub fn unified<T>(build: impl FnOnce() -> T) -> T {
    platform::untabbed();
    PENDING.with(|p| p.set(true));
    let built = build();
    PENDING.with(|p| p.set(false));
    platform::dock_icon(ICON);
    built
}

/// The backend's attributes hook: every window is born in the app's appearance, and the one being built
/// under `unified` loses its title bar's fill and title, its content running under it.
pub fn attributes(attributes: WindowAttributes) -> WindowAttributes {
    let attributes = platform::framed(attributes, crate::appearance::framed());
    let attributes = platform::owned(attributes, OWNER.with(Cell::take));
    if !PENDING.with(|p| p.replace(false)) {
        return attributes;
    }
    platform::unify(attributes)
}

/// Builds a window with `build`, its winit window made there, so it stays above `owner` and goes with it: Windows'
/// owned window; macOS keeps it a window of its own, the system's order and Spaces deciding.
pub fn owned<T>(owner: &slint::Window, build: impl FnOnce() -> T) -> T {
    OWNER.with(|o| o.set(platform::handle(owner)));
    let built = build();
    OWNER.with(|o| o.set(None));
    built
}

/// The system's parts around the app in its appearance, or the system's own for none: on macOS the
/// application's, which its windows, menus, panels and alerts take; elsewhere `window`'s title bar.
pub fn appearance(window: &slint::Window, light: Option<bool>) {
    platform::appearance(window, light);
}

/// Whether the system's appearance, as `window` reads it while it keeps none of its own, is light.
pub fn system_light(window: &slint::Window) -> bool {
    use slint::winit_030::winit::window::Theme;
    window.with_winit_window(|w| w.theme()).flatten() == Some(Theme::Light)
}

/// Centres the traffic lights in a bar `bar` points high and answers the room they take from the
/// window's left edge; zero when they are hidden (full screen) or the system draws its own bar.
pub fn traffic_lights(window: &slint::Window, bar: f32) -> f32 {
    window.with_winit_window(|w| if w.fullscreen().is_some() { 0.0 } else { platform::traffic_lights(w, f64::from(bar)) }).unwrap_or(0.0)
}

/// Calls `relay`, told whether the window entered full screen, once each full-screen transition of `window`
/// has ended: winit reads it out of full screen only after the last resize of its way out, by when AppKit
/// has laid the lights back at its own place.
pub fn after_full_screen(window: &Window, relay: impl Fn(bool) + 'static) {
    platform::after_full_screen(window, relay);
}

thread_local! {
    /// The last press on the bar's room, which the drag swallows before Slint could pair two.
    static LAST_PRESS: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// A press on the bar's empty room moves the window as a title bar does, and a second within the
/// double-click interval does what the person set for one; elsewhere the system's bar stays.
pub fn room_pressed(window: &slint::Window) {
    if !cfg!(target_os = "macos") {
        return;
    }
    let now = Instant::now();
    let second = LAST_PRESS.with(|l| l.replace(Some(now))).is_some_and(|t| now - t <= crate::system::double_click());
    window.with_winit_window(|w| {
        if !second {
            let _ = w.drag_window();
            return;
        }
        LAST_PRESS.with(|l| l.set(None));
        match platform::double_click_action() {
            Action::Minimise => w.set_minimized(true),
            Action::Zoom => w.set_maximized(!w.is_maximized()),
            Action::Nothing => {}
        }
    });
}

enum Action {
    Zoom,
    Minimise,
    Nothing,
}

#[cfg(target_os = "macos")]
mod platform {
    use super::Action;
    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_app_kit::{NSView, NSWindow, NSWindowButton, NSWindowDidEnterFullScreenNotification, NSWindowDidExitFullScreenNotification};
    use objc2_foundation::{NSNotification, NSNotificationCenter, NSPoint, NSString, NSUserDefaults};
    use std::ptr::NonNull;
    use slint::winit_030::winit::platform::macos::WindowAttributesExtMacOS;
    use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use slint::winit_030::winit::window::{Window, WindowAttributes};

    pub fn unify(attributes: WindowAttributes) -> WindowAttributes {
        attributes.with_titlebar_transparent(true).with_fullsize_content_view(true).with_title_hidden(true)
    }

    /// A window keeps no appearance of its own, so it follows the application's, laid by `appearance`.
    pub fn framed(attributes: WindowAttributes, _: Option<bool>) -> WindowAttributes {
        attributes
    }

    /// `NSApp.appearance`, Aqua or Dark Aqua, named, nil for the system's: `NSAppearance`'s typed binding sits in an
    /// AppKit feature the rest of the app never needs. Every window, menu, panel and alert without its own takes it.
    pub fn appearance(_: &slint::Window, light: Option<bool>) {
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

    /// A second window, the manual's, stands apart: never a tab of the main one, which AppKit would make by default.
    pub fn untabbed() {
        if let Some(mtm) = objc2::MainThreadMarker::new() {
            NSWindow::setAllowsAutomaticWindowTabbing(false, mtm);
        }
    }

    pub fn handle(_: &slint::Window) -> Option<isize> {
        None
    }

    pub fn owned(attributes: WindowAttributes, _: Option<isize>) -> WindowAttributes {
        attributes
    }

    pub fn dock_icon(png: &[u8]) {
        let Some(mtm) = objc2::MainThreadMarker::new() else { return };
        let data = objc2_foundation::NSData::with_bytes(png);
        let Some(image) = objc2_app_kit::NSImage::initWithData(objc2::AllocAnyThread::alloc(), &data) else { return };
        // SAFETY: on the main thread, with an image AppKit retains for as long as it shows it.
        unsafe { objc2_app_kit::NSApplication::sharedApplication(mtm).setApplicationIconImage(Some(&image)) };
    }

    /// The close key's distance from the window's left edge, as AppKit sets it beside a tall toolbar.
    const LEAD: f64 = 20.0;

    /// The `NSWindow` winit draws in.
    pub(crate) fn ns_window(window: &Window) -> Option<Retained<NSWindow>> {
        let handle = window.window_handle().ok()?;
        let RawWindowHandle::AppKit(handle) = handle.as_raw() else { return None };
        // SAFETY: winit hands out its live `NSView`, read here on the main thread that owns it.
        let view: &NSView = unsafe { handle.ns_view.cast().as_ref() };
        view.window()
    }

    /// Each end of a full-screen transition calls `relay` on the loop's next turn, once winit and AppKit
    /// have both settled the window; the observers last as long as the window, the app's whole run.
    pub fn after_full_screen(window: &Window, relay: impl Fn(bool) + 'static) {
        let Some(ns_window) = ns_window(window) else { return };
        let (relay, center) = (std::rc::Rc::new(relay), NSNotificationCenter::defaultCenter());
        let object: &AnyObject = &ns_window;
        // SAFETY: AppKit's own notification names, read on the main thread.
        for (name, entered) in unsafe { [(NSWindowDidEnterFullScreenNotification, true), (NSWindowDidExitFullScreenNotification, false)] } {
            let relay = relay.clone();
            let block = RcBlock::new(move |_: NonNull<NSNotification>| {
                let relay = relay.clone();
                slint::Timer::single_shot(std::time::Duration::ZERO, move || relay(entered));
            });
            // SAFETY: with no queue the block runs where AppKit posts a window's notifications, the main thread.
            std::mem::forget(unsafe { center.addObserverForName_object_queue_usingBlock(Some(name), Some(object), None, &block) });
        }
    }

    /// AppKit lays the lights again on every resize, so each call lays them back; the room is the zoom
    /// key's right edge plus the close key's margin, as far from the lights as they sit from the edge.
    pub fn traffic_lights(window: &Window, bar: f64) -> f32 {
        let Some(ns_window) = ns_window(window) else { return 0.0 };
        let (Some(close), Some(zoom)) = (ns_window.standardWindowButton(NSWindowButton::CloseButton), ns_window.standardWindowButton(NSWindowButton::ZoomButton)) else {
            return 0.0;
        };
        if zoom.isHidden() {
            return 0.0;
        }
        // The keys' row is the title bar's container: as high as the bar, its keys centred in it.
        if let Some(row) = unsafe { close.superview().and_then(|v| v.superview()) } {
            let mut frame = row.frame();
            frame.size.height = bar;
            frame.origin.y = ns_window.frame().size.height - bar;
            row.setFrame(frame);
        }
        // AppKit's spacing between the keys, laid from `LEAD` whatever x they stand at now.
        let gap = ns_window.standardWindowButton(NSWindowButton::MiniaturizeButton).map_or(20.0, |m| m.frame().origin.x - close.frame().origin.x);
        for (i, key) in [NSWindowButton::CloseButton, NSWindowButton::MiniaturizeButton, NSWindowButton::ZoomButton].into_iter().enumerate() {
            if let Some(key) = ns_window.standardWindowButton(key) {
                let at = key.frame();
                key.setFrameOrigin(NSPoint::new(LEAD + gap * i as f64, ((bar - at.size.height) / 2.0).round()));
            }
        }
        let (close, zoom) = (close.frame(), zoom.frame());
        (zoom.origin.x + zoom.size.width + close.origin.x) as f32
    }

    /// `AppleActionOnDoubleClick`: Maximize (the default), Minimize or None.
    pub fn double_click_action() -> Action {
        let defaults = NSUserDefaults::standardUserDefaults();
        let set = defaults.stringForKey(&NSString::from_str("AppleActionOnDoubleClick")).map(|s| s.to_string());
        match set.as_deref() {
            Some("Minimize") => Action::Minimise,
            Some("None") => Action::Nothing,
            _ => Action::Zoom,
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use super::Action;
    use slint::winit_030::WinitWindowAccessor;
    use slint::winit_030::winit::window::{Theme, Window, WindowAttributes};

    pub fn unify(attributes: WindowAttributes) -> WindowAttributes {
        attributes
    }

    fn theme(light: bool) -> Theme {
        if light { Theme::Light } else { Theme::Dark }
    }

    /// The system's title bar in the app's appearance from the window's birth, the system's for none.
    pub fn framed(attributes: WindowAttributes, light: Option<bool>) -> WindowAttributes {
        attributes.with_theme(light.map(theme))
    }

    /// The title bar of a window already made; one not made yet takes it at birth (`framed`).
    pub fn appearance(window: &slint::Window, light: Option<bool>) {
        window.with_winit_window(|w| w.set_theme(light.map(theme)));
    }

    /// Windows takes the icon from the window's own `icon`.
    pub fn dock_icon(_: &[u8]) {}

    pub fn untabbed() {}

    /// The window's `HWND`, which an owned window names.
    #[cfg(target_os = "windows")]
    pub fn handle(window: &slint::Window) -> Option<isize> {
        use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let raw = window.with_winit_window(|w| w.window_handle().ok().map(|h| h.as_raw()))??;
        match raw {
            RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
            _ => None,
        }
    }

    #[cfg(target_os = "windows")]
    pub fn owned(attributes: WindowAttributes, owner: Option<isize>) -> WindowAttributes {
        use slint::winit_030::winit::platform::windows::WindowAttributesExtWindows;
        match owner {
            Some(owner) => attributes.with_owner_window(owner),
            None => attributes,
        }
    }

    #[cfg(not(target_os = "windows"))]
    pub fn handle(_: &slint::Window) -> Option<isize> {
        None
    }

    #[cfg(not(target_os = "windows"))]
    pub fn owned(attributes: WindowAttributes, _: Option<isize>) -> WindowAttributes {
        attributes
    }

    pub fn traffic_lights(_: &Window, _: f64) -> f32 {
        0.0
    }

    pub fn after_full_screen(_: &Window, _: impl Fn(bool) + 'static) {}

    pub fn double_click_action() -> Action {
        Action::Nothing
    }
}
