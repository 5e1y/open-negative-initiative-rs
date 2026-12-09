//! The manual: its pages on the site, the section each "?" opens, and the window of ONI's own that shows them beside
//! the main one; where no webview can stand, the person's browser shows the same page.

pub use oni_engine::manual::*;

/// Shows `url` in the manual's window beside `main`, built at its first opening, `data` holding the webview's own
/// files where the system asks a folder; with no webview, the person's browser shows it.
pub fn open(main: &crate::MainWindow, url: &str, data: &std::path::Path) {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    window::open(main, url, data);
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = (main, data);
        crate::system::open_url(url);
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub use window::read_page;

/// No webview stands where the browser shows the manual: no page to read.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn read_page(_: impl Fn(String) + Send + 'static) -> bool {
    false
}

/// The main window out of full screen: a page asked during it opens now, the manual's window beside it.
pub fn full_screen_left(main: &crate::MainWindow) {
    #[cfg(target_os = "macos")]
    window::full_screen_left(main);
    #[cfg(not(target_os = "macos"))]
    let _ = main;
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod window;
