//! The manual's own window: a Slint window holding the site's page in a child webview over its whole surface, built
//! at its first opening and dropped as the window closes, so a closed manual holds no page.

use super::{Visit, elsewhere, visit};
use crate::{MainWindow, ManualWindow, timing};
use slint::ComponentHandle;
use slint::winit_030::winit::event::WindowEvent;
use slint::winit_030::{EventResult, WinitWindowAccessor};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;
use wry::dpi::{PhysicalPosition, PhysicalSize};
use wry::{NewWindowResponse, Rect, WebView, WebViewBuilder};

/// The window and the webview over it, none while the window stands closed.
struct Manual {
    ui: ManualWindow,
    view: Rc<RefCell<Option<WebView>>>,
    /// The webview's own files in the support folder, one context for every build (WebView2).
    #[cfg(target_os = "windows")]
    context: RefCell<Option<wry::WebContext>>,
}

thread_local! {
    static MANUAL: RefCell<Option<Rc<Manual>>> = const { RefCell::new(None) };
    /// While a webview is built: WebView2 runs a message loop of its own meanwhile, through which the app may ask again.
    static BUILDING: Cell<bool> = const { Cell::new(false) };
    /// The page asked while a webview is built or full screen is left, with its folder: the last one asked shows.
    static ASKED: RefCell<Option<(String, PathBuf)>> = const { RefCell::new(None) };
}

pub(super) fn open(main: &MainWindow, url: &str, data: &Path) {
    if BUILDING.get() {
        ASKED.set(Some((url.to_owned(), data.to_owned())));
        return;
    }
    // A full-screen window keeps its Space to itself, the manual's window shown on another: it leaves it first.
    #[cfg(target_os = "macos")]
    if main.window().with_winit_window(|w| w.fullscreen().is_some()).unwrap_or(false) {
        ASKED.set(Some((url.to_owned(), data.to_owned())));
        main.window().with_winit_window(|w| w.set_fullscreen(None));
        return;
    }
    let Some(manual) = MANUAL.with_borrow(Clone::clone).or_else(|| made(main)) else { return crate::system::open_url(url) };
    let loaded = manual.view.borrow().as_ref().map(|v| v.load_url(url));
    match loaded {
        Some(Ok(())) => raise(&manual.ui, main),
        Some(Err(e)) => fallback(url, &e),
        None => build(manual, main, url, data),
    }
}

/// The main window out of full screen: the page asked while it was opens now.
#[cfg(target_os = "macos")]
pub(super) fn full_screen_left(main: &MainWindow) {
    if !BUILDING.get()
        && let Some((url, data)) = ASKED.take()
    {
        open(main, &url, &data);
    }
}

/// Reads the manual's page as its webview holds it: its address, how far it loaded and whether the site lays it alone,
/// for a bench; false while no page stands.
pub fn read_page(reply: impl Fn(String) + Send + 'static) -> bool {
    let Some(manual) = MANUAL.with_borrow(Clone::clone) else { return false };
    let script = "[location.href, document.readyState, document.documentElement.classList.contains('help-app') ? 'alone' : 'framed'].join(' ')";
    manual.view.borrow().as_ref().is_some_and(|v| v.evaluate_script_with_callback(script, reply).is_ok())
}

/// The window, right of the main one, its webview following its size and dropped as it closes.
fn made(main: &MainWindow) -> Option<Rc<Manual>> {
    let made = crate::chrome::owned(main.window(), ManualWindow::new);
    let ui = made.map_err(|e| timing::line(&format!("manual: no window ({e}); the browser shows the page"))).ok()?;
    crate::appearance::lay(&ui, crate::appearance::light());
    place(&ui, main);
    let view: Rc<RefCell<Option<WebView>>> = Rc::default();
    let follow = view.clone();
    ui.window().on_winit_window_event(move |_, event| {
        if let WindowEvent::Resized(size) = event
            && let Some(v) = follow.borrow().as_ref()
        {
            let _ = v.set_bounds(whole(size.width, size.height));
        }
        EventResult::Propagate
    });
    let closing = view.clone();
    ui.window().on_close_requested(move || {
        closing.borrow_mut().take();
        slint::CloseRequestResponse::HideWindow
    });
    #[cfg(target_os = "windows")]
    let manual = Rc::new(Manual { ui, view, context: RefCell::new(None) });
    #[cfg(not(target_os = "windows"))]
    let manual = Rc::new(Manual { ui, view });
    MANUAL.set(Some(manual.clone()));
    Some(manual)
}

/// Right of the main window on its screen, pulled back over it where the screen ends, as tall as the screen holds.
fn place(ui: &ManualWindow, main: &MainWindow) {
    let scale = main.window().scale_factor();
    let px = |length: f32| (length * scale).round() as i32;
    let (at, size, gap) = (main.window().position(), main.window().size(), px(ui.get_gap()));
    let (mut width, mut height) = (px(ui.get_natural_width()), px(ui.get_natural_height()));
    let (mut x, mut y) = (at.x + size.width as i32 + gap, at.y);
    let screen = main.window().with_winit_window(|w| w.current_monitor().map(|m| (m.position(), m.size()))).flatten();
    if let Some((origin, span)) = screen {
        (width, height) = (width.min(span.width as i32), height.min(span.height as i32));
        x = x.min(origin.x + span.width as i32 - width).max(origin.x);
        y = y.min(origin.y + span.height as i32 - height).max(origin.y);
    }
    ui.window().set_position(slint::PhysicalPosition::new(x, y));
    ui.window().set_size(slint::PhysicalSize::new(width.max(1) as u32, height.max(1) as u32));
}

/// Shows the window and lays the webview over it once winit has made it; any failure leaves the page to the browser.
fn build(manual: Rc<Manual>, main: &MainWindow, url: &str, data: &Path) {
    if let Err(e) = manual.ui.show() {
        return fallback(url, &e);
    }
    BUILDING.set(true);
    let (main, page, data) = (main.as_weak(), url.to_owned(), data.to_owned());
    let spawned = slint::spawn_local(async move {
        let built = match manual.ui.window().winit_window().await {
            Ok(winit) => webview(&manual, &winit, &page, &data),
            Err(e) => Err(e.to_string()),
        };
        BUILDING.set(false);
        match built {
            Ok(view) => {
                manual.view.replace(Some(view));
                if let Some(main) = main.upgrade() {
                    raise(&manual.ui, &main);
                }
            }
            Err(e) => {
                let _ = manual.ui.hide();
                MANUAL.set(None);
                fallback(&page, &e);
            }
        }
        if let (Some((url, data)), Some(main)) = (ASKED.take(), main.upgrade()) {
            open(&main, &url, &data);
        }
    });
    if let Err(e) = spawned {
        BUILDING.set(false);
        fallback(url, &e);
    }
}

/// The webview over the whole window, on `url`, in the canvas's ground until the page draws. No borrow of the app's
/// state stands across the build, which WebView2 runs inside a message loop of its own.
fn webview(manual: &Manual, winit: &slint::winit_030::winit::window::Window, url: &str, data: &Path) -> Result<WebView, String> {
    let (ground, size) = (manual.ui.get_ground(), winit.inner_size());
    #[cfg(target_os = "windows")]
    let mut context = manual.context.take().unwrap_or_else(|| wry::WebContext::new(Some(data.join("Manual"))));
    #[cfg(target_os = "windows")]
    let builder = WebViewBuilder::new_with_web_context(&mut context);
    #[cfg(not(target_os = "windows"))]
    let builder = {
        let _ = data;
        WebViewBuilder::new()
    };
    let built = builder
        .with_url(url)
        .with_focused(!background())
        .with_background_color((ground.red(), ground.green(), ground.blue(), 255))
        .with_bounds(whole(size.width, size.height))
        .with_navigation_handler(navigated)
        .with_new_window_req_handler(|url, _| {
            if elsewhere(&url) {
                crate::system::open_url(&url);
            }
            NewWindowResponse::Deny
        })
        .build_as_child(winit)
        .map_err(|e| e.to_string());
    #[cfg(target_os = "windows")]
    manual.context.replace(Some(context));
    built
}

/// A navigation of the webview: the manual's pages stay, asked the app's way; any other page leaves for the browser.
fn navigated(url: String) -> bool {
    match visit(&url) {
        Visit::Show => true,
        Visit::InApp(page) => {
            // Loaded once the webview's handler has returned, as it may not be entered again from within.
            slint::Timer::single_shot(Duration::ZERO, move || {
                let Some(manual) = MANUAL.with_borrow(Clone::clone) else { return };
                if let Some(Err(e)) = manual.view.borrow().as_ref().map(|v| v.load_url(&page)) {
                    timing::line(&format!("manual: a page does not load ({e})"));
                }
            });
            false
        }
        Visit::Browser => {
            crate::system::open_url(&url);
            false
        }
        Visit::Refuse => false,
    }
}

/// The manual brought before the main window: key where the person works in ONI, only ordered above it in a run
/// kept behind the person's work.
fn raise(ui: &ManualWindow, main: &MainWindow) {
    #[cfg(target_os = "macos")]
    {
        use objc2_app_kit::NSWindowOrderingMode;
        let ns = |w: &slint::Window| w.with_winit_window(crate::chrome::ns_window).flatten();
        if let (Some(manual), Some(main)) = (ns(ui.window()), ns(main.window())) {
            if background() {
                manual.orderWindow_relativeTo(NSWindowOrderingMode::Above, main.windowNumber());
            } else {
                manual.makeKeyAndOrderFront(None);
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        let _ = main;
        if !background() {
            ui.window().with_winit_window(|w| w.focus_window());
        }
    }
}

fn whole(width: u32, height: u32) -> Rect {
    Rect { position: PhysicalPosition::new(0, 0).into(), size: PhysicalSize::new(width, height).into() }
}

/// No webview: the browser shows the page, and the log says why in the system's words.
fn fallback(url: &str, why: &dyn std::fmt::Display) {
    timing::line(&format!("manual: no webview ({why}); the browser shows the page"));
    crate::system::open_url(url);
}

/// A bench, or `ONI_BACKGROUND=1`, runs behind the person's work: nothing of the manual takes the focus.
fn background() -> bool {
    crate::bench::requested().is_some() || std::env::var_os("ONI_BACKGROUND").is_some_and(|v| v == "1")
}
