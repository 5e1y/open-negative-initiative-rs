//! The desktop shell of Open Negative Initiative: the window, the bar, the panel, the canvas and the
//! gallery, drawn by Slint and driven by the editing model of `oni-core`.

/// The interface's toolkit, for the studio reading the app's state that holds its types.
pub use slint;
pub mod adobe_dng;
pub mod anonymity;
pub mod sound;
pub mod stage;
pub mod app;
pub mod appearance;
pub mod bench;
pub mod chrome;
pub mod decode_gate;
pub mod demos;
pub mod display;
pub mod editors;
pub mod export;
pub mod fields;
pub mod flat_fields;
pub mod gallery;
pub mod heal;
pub mod histogram;
pub mod hz;
pub mod instance;
pub mod keycaps;
#[cfg(test)]
mod interface_drawing;
pub mod language;
pub mod latest;
pub mod library;
pub mod link;
pub mod loupe;
pub mod manual;
#[cfg(target_os = "macos")]
pub mod mapped;
pub mod measuring;
pub mod migration;
pub mod motion;
pub mod on_screen;
pub mod organise;
pub mod outside;
pub mod passes;
pub mod pasteboard;
pub mod patches;
pub mod phone;
pub mod picking;
pub mod platform;
pub mod preferences;
pub mod starter;
pub mod proof;
pub mod report;
pub mod render;
pub mod roll_previews;
pub mod scans;
pub mod sidebar;
pub mod slider_track;
pub mod stocks;
pub mod store;
pub mod system;
pub mod tabs;
pub mod thumbnails;
pub mod ticket;
pub mod timing;
pub mod track;
pub mod tutorial;
pub mod tree_pick;
pub mod updates;
pub mod update_install;
pub mod viewport;
pub mod web;
pub mod travels;
pub mod watchdog;
pub mod wrapped;

pub use oni_ui::*;
