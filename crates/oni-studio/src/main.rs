//! ONI on GPUI: one window whose modules follow its screens (library, gallery, Prepare, the editor and its tools,
//! export, welcome, Wrapped) over ONI's own engine.

#[cfg(target_os = "macos")]
mod app;
#[cfg(target_os = "macos")]
mod ds;
#[cfg(target_os = "macos")]
mod library;
#[cfg(target_os = "macos")]
mod gallery;
#[cfg(target_os = "macos")]
mod prepare;
#[cfg(target_os = "macos")]
mod editor;
#[cfg(target_os = "macos")]
mod export;
#[cfg(target_os = "macos")]
mod welcome;
#[cfg(target_os = "macos")]
mod wrapped;
#[cfg(target_os = "macos")]
mod help;
#[cfg(target_os = "macos")]
mod kit;
#[cfg(target_os = "macos")]
mod presets;
#[cfg(target_os = "macos")]
mod projects;
#[cfg(target_os = "macos")]
mod scripting;
#[cfg(target_os = "macos")]
mod studio;
#[cfg(all(test, target_os = "macos"))]
mod checks;

#[cfg(target_os = "macos")]
fn main() {
    app::window::run();
}

/// The canvas lies in an IOSurface GPUI samples in place, which only macOS has.
#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("oni-studio runs on macOS alone for now.");
}
