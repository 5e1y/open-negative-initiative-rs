//! The manual's own window: the site's page in the system's webview over the whole of a window beside the main one,
//! built at its first opening and dropped as it closes; where no webview stands, the person's browser shows the page.

use crate::ds::theme::{self, c, px};
use gpui::{App, AppContext, Bounds, Context, IntoElement, Render, Styled, Subscription, Window, WindowHandle, div, point, size};
use oni_engine::manual::{Visit, elsewhere, visit};
use oni_engine::{system, timing};
use std::cell::{Cell, RefCell};
use wry::dpi::{LogicalPosition, LogicalSize};
use wry::{NewWindowResponse, Rect, WebView, WebViewBuilder};

/// The window's natural size, and its gap from the main window's right edge.
const WIDTH: f32 = 520.0;
const HEIGHT: f32 = 720.0;
const GAP: f32 = 8.0;

thread_local! {
    static MANUAL: RefCell<Option<WindowHandle<Page>>> = const { RefCell::new(None) };
    /// While the window is built, or the main one leaves full screen: the page asked meanwhile, the last one, shows.
    static BUILDING: Cell<bool> = const { Cell::new(false) };
    static PENDING: RefCell<Option<String>> = const { RefCell::new(None) };
    static LEAVING: RefCell<Option<(gpui::Entity<()>, Subscription)>> = const { RefCell::new(None) };
    static ASKED: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// The page a scripted run asked, which a check reads in place of the window opened.
pub fn asked() -> Option<String> {
    ASKED.with(|a| a.borrow().clone())
}

/// Whether `window` is the manual's.
pub fn is(window: gpui::AnyWindowHandle) -> bool {
    MANUAL.with_borrow(|m| m.is_some_and(|h| gpui::AnyWindowHandle::from(h) == window))
}

/// The manual's window, showing `url`, raised beside `main`: built at its first opening, the page loaded in it after.
pub fn open(url: String, main: &mut Window, cx: &mut App) {
    if std::env::var_os("ONI_STUDIO_STEPS").is_some() {
        return ASKED.set(Some(url));
    }
    if BUILDING.get() {
        return PENDING.set(Some(url));
    }
    // A full-screen window keeps its Space to itself, the manual's shown on another: it leaves full screen first.
    if main.is_fullscreen() {
        return leave_full_screen(url, main, cx);
    }
    if let Some(handle) = MANUAL.with_borrow(|m| *m) {
        let loaded = handle.update(cx, |page, window, _| page.view.as_ref().map(|v| v.load_url(&url).map(|()| raise(window, main))));
        match loaded {
            Ok(Some(Ok(()))) => return,
            Ok(Some(Err(e))) => return fallback(&url, &e),
            _ => MANUAL.set(None),
        }
    }
    build(url, main, cx);
}

/// Full screen left, then the page asked meanwhile opens.
fn leave_full_screen(url: String, main: &mut Window, cx: &mut App) {
    PENDING.set(Some(url));
    // An entity of its own watches, as the studio's own is held while its menu answers.
    let watcher = cx.new(|_| ());
    let left = watcher.update(cx, |_, cx| {
        cx.observe_window_bounds(main, |_, window, cx| {
            if !window.is_fullscreen()
                && let Some(url) = PENDING.take()
            {
                App::defer(cx, |_| drop(LEAVING.take()));
                open(url, window, cx);
            }
        })
    });
    LEAVING.set(Some((watcher, left)));
    main.toggle_fullscreen();
}

/// The window right of `main`, pulled back over it where the screen ends, the webview laid over it once it stands.
fn build(url: String, main: &mut Window, cx: &mut App) {
    let at = main.bounds();
    let screen = main.display(cx).map(|d| d.bounds().size).unwrap_or(size(px(WIDTH), px(HEIGHT)));
    let (width, height) = (px(WIDTH).min(screen.width), px(HEIGHT).min(screen.height));
    let x = (at.origin.x + at.size.width + px(GAP)).min(screen.width - width).max(px(0.0));
    let y = at.origin.y.min(screen.height - height).max(px(0.0));
    let options = gpui::WindowOptions {
        window_bounds: Some(gpui::WindowBounds::Windowed(Bounds { origin: point(x, y), size: size(width, height) })),
        titlebar: Some(gpui::TitlebarOptions { title: Some(oni_i18n::tr("ONI Manual").into()), appears_transparent: false, traffic_light_position: None }),
        focus: !background(),
        show: true,
        display_id: main.display(cx).map(|d| d.id()),
        window_background: gpui::WindowBackgroundAppearance::Opaque,
        ..Default::default()
    };
    BUILDING.set(true);
    let failure = std::rc::Rc::new(RefCell::new(None));
    let (failed, first) = (failure.clone(), url.clone());
    let opened = cx.open_window(options, move |window, cx| {
        let view = webview(&first, window, cx).map_err(|e| failed.replace(Some(e))).ok();
        let shown = cx.new(|cx| Page { view, followed: cx.observe_window_bounds(window, |p: &mut Page, w, _| p.follow(w)) });
        let closing = shown.downgrade();
        window.on_window_should_close(cx, move |_, cx| {
            // A closed manual holds no page: its webview goes with it.
            let _ = closing.update(cx, |p, _| p.view = None);
            MANUAL.set(None);
            true
        });
        shown
    });
    cx.spawn(async move |cx| {
        let opened = opened.await;
        BUILDING.set(false);
        let last = PENDING.take();
        cx.update(|cx| match (opened, failure.take()) {
            (Ok(handle), None) => {
                MANUAL.set(Some(handle));
                if let Some(later) = last {
                    let _ = handle.update(cx, |page, _, _| page.view.as_ref().map(|v| v.load_url(&later)));
                }
            }
            (Ok(handle), Some(why)) => {
                let _ = handle.update(cx, |_, window, _| window.remove_window());
                fallback(&last.unwrap_or(url), &why);
            }
            (Err(why), _) => fallback(&last.unwrap_or(url), &why),
        });
    })
    .detach();
}

/// The webview over the whole window, on `url`, in the canvas's ground until the page draws.
fn webview(url: &str, window: &mut Window, cx: &mut App) -> Result<WebView, String> {
    let [r, g, b, _] = theme::CANVAS.now().to_be_bytes();
    let later = cx.to_async();
    let navigated = move |to: String| match visit(&to) {
        Visit::Show => true,
        Visit::InApp(page) => {
            // Loaded once the webview's handler has returned, as it may not be entered again from within.
            later.spawn(async move |cx| cx.update(|cx| shown_in_app(&page, cx))).detach();
            false
        }
        Visit::Browser => {
            system::open_url(&to);
            false
        }
        Visit::Refuse => false,
    };
    let built = WebViewBuilder::new()
        .with_url(url)
        .with_focused(!background())
        .with_background_color((r, g, b, 255))
        .with_bounds(whole(window.viewport_size()))
        .with_navigation_handler(navigated)
        .with_new_window_req_handler(|to, _| {
            if elsewhere(&to) {
                system::open_url(&to);
            }
            NewWindowResponse::Deny
        })
        .build_as_child(window);
    built.map_err(|e| e.to_string())
}

fn shown_in_app(page: &str, cx: &mut App) {
    let Some(handle) = MANUAL.with_borrow(|m| *m) else { return };
    if let Ok(Some(Err(e))) = handle.update(cx, |p, _, _| p.view.as_ref().map(|v| v.load_url(page))) {
        timing::line(&format!("manual: a page does not load ({e})"));
    }
}

/// The manual brought before the main window: key where the person works in ONI, only ordered above it in a run
/// kept behind the person's work.
fn raise(manual: &Window, main: &Window) {
    if !background() {
        return manual.activate_window();
    }
    if let (Some(manual), Some(main)) = (ns_window(manual), ns_window(main)) {
        // SAFETY: both are live NSWindows read on the main thread; 1 is NSWindowAbove.
        unsafe {
            let number: isize = objc2::msg_send![main, windowNumber];
            let _: () = objc2::msg_send![manual, orderWindow: 1isize, relativeTo: number];
        }
    }
}

/// The NSWindow GPUI draws `window` in.
fn ns_window(window: &Window) -> Option<&objc2::runtime::AnyObject> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let RawWindowHandle::AppKit(h) = HasWindowHandle::window_handle(window).ok()?.as_raw() else { return None };
    let view = h.ns_view.as_ptr() as *const objc2::runtime::AnyObject;
    // SAFETY: the handle is the window's live NSView, read on the main thread.
    unsafe { objc2::msg_send![&*view, window] }
}

fn whole(size: gpui::Size<gpui::Pixels>) -> Rect {
    Rect { position: LogicalPosition::new(0.0, 0.0).into(), size: LogicalSize::new(f32::from(size.width), f32::from(size.height)).into() }
}

/// No webview: the browser shows the page, and the log says why in the system's words.
fn fallback(url: &str, why: &dyn std::fmt::Display) {
    timing::line(&format!("manual: no webview ({why}); the browser shows the page"));
    system::open_url(url);
}

/// `ONI_BACKGROUND=1` runs behind the person's work: nothing of the manual takes the focus.
fn background() -> bool {
    std::env::var("ONI_BACKGROUND").is_ok_and(|v| v == "1")
}

/// The window's view: the canvas's ground under the webview, which follows its size.
pub struct Page {
    view: Option<WebView>,
    followed: Subscription,
}

impl Page {
    fn follow(&mut self, window: &mut Window) {
        if let Some(v) = &self.view
            && let Err(e) = v.set_bounds(whole(window.viewport_size()))
        {
            timing::line(&format!("manual: the page does not follow its window ({e})"));
        }
    }
}

impl Render for Page {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let _ = &self.followed;
        div().size_full().bg(c(theme::CANVAS))
    }
}
