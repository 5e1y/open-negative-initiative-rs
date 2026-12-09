//! The desktop shell of Open Negative Initiative: the window, the bar, the panel, the canvas and the
//! gallery, drawn by Slint and driven by the editing model of `oni-core`.

/// The interface's toolkit, for the studio reading the app's state that holds its types.
pub use slint;
pub use oni_engine::adobe_dng;
pub use oni_engine::anonymity;
pub use oni_engine::sound;
pub use oni_engine::stage;
pub mod app;
pub mod appearance;
pub mod bench;
pub mod chrome;
pub use oni_engine::decode_gate;
pub mod demos;
pub use oni_engine::display;
pub mod editors;
pub use oni_engine::export;
pub use oni_engine::fields;
pub use oni_engine::flat_fields;
pub use oni_engine::gallery;
pub use oni_engine::heal;
pub use oni_engine::histogram;
pub mod hz;
pub mod instance;
pub mod keycaps;
#[cfg(test)]
mod interface_drawing;
#[cfg(test)]
mod system_tests;
pub mod language;
pub use oni_engine::latest;
pub use oni_engine::library;
pub mod link;
pub use oni_engine::loupe;
pub mod manual;
#[cfg(target_os = "macos")]
pub mod mapped;
pub use oni_engine::measuring;
pub use oni_engine::migration;
pub mod motion;
pub mod on_screen;
pub mod organise;
pub mod outside;
pub use oni_engine::passes;
pub mod pasteboard;
pub use oni_engine::patches;
pub mod phone;
pub mod picking;
pub use oni_engine::platform;
pub use oni_engine::preferences;
pub mod starter;
pub use oni_engine::proof;
pub use oni_engine::report;
pub use oni_engine::render;
pub use oni_engine::roll_previews;
pub use oni_engine::scans;
pub mod sidebar;
pub mod slider_track;
pub mod stocks;
pub use oni_engine::store;
pub use oni_engine::system;
pub mod tabs;
pub use oni_engine::thumbnails;
pub use oni_engine::ticket;
pub use oni_engine::timing;
pub use oni_engine::track;
pub mod tutorial;
pub mod tree_pick;
pub use oni_engine::updates;
pub use oni_engine::update_install;
pub use oni_engine::viewport;
pub use oni_engine::web;
pub mod travels;
pub mod watchdog;
pub use oni_engine::wrapped;

pub use oni_ui::*;
