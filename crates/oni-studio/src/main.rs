//! ONI's editor on GPUI: one window, the canvas drawn by ONI's own engine and the panel laid from `oni-params`.
//! `oni-studio <roll folder>` opens the roll's first photo; ← and → walk the roll, ⌘Z and ⇧⌘Z the history.

mod appearance;
mod prepare_draft;
mod balance_ahead;
#[cfg(target_os = "macos")]
mod canisters;
mod canvas;
mod dedust_pane;
#[cfg(all(test, target_os = "macos"))]
mod canvas_tests;
mod clicks;
#[cfg(target_os = "macos")]
mod converting;
mod cropping;
mod crop_board;
mod diagnostic;
mod ds;
mod invite;
mod stripes;
#[cfg(test)]
mod equivalence;
#[cfg(target_os = "macos")]
mod export_mode;
mod export_line;
mod export_rows;
mod export_weight;
mod export_sheet;
#[cfg(target_os = "macos")]
mod export_presets;
#[cfg(target_os = "macos")]
mod export_profiles;
#[cfg(target_os = "macos")]
mod export_papers;
#[cfg(target_os = "macos")]
mod wrapped;
#[cfg(target_os = "macos")]
mod wrapped_view;
#[cfg(target_os = "macos")]
mod wrapped_cards;
#[cfg(target_os = "macos")]
mod welcome;
#[cfg(target_os = "macos")]
mod welcome_view;
#[cfg(target_os = "macos")]
mod exporting;
#[cfg(target_os = "macos")]
mod eyes;
#[cfg(target_os = "macos")]
mod geom;
#[cfg(target_os = "macos")]
mod filtering;
#[cfg(target_os = "macos")]
mod gallery;
#[cfg(target_os = "macos")]
mod histogram;
#[cfg(target_os = "macos")]
mod kit;
mod kit_search;
mod kit_view;
mod launch;
mod state;
mod medals;
#[cfg(target_os = "macos")]
mod modes;
#[cfg(target_os = "macos")]
mod navigate;
#[cfg(target_os = "macos")]
mod panel;
#[cfg(target_os = "macos")]
mod pasting;
mod popup;
mod tile_drag;
#[cfg(target_os = "macos")]
mod prepare_window;
#[cfg(target_os = "macos")]
mod preparing;
#[cfg(test)]
mod rests;
mod roll_blocks;
#[cfg(target_os = "macos")]
mod editor_flat;
#[cfg(target_os = "macos")]
mod finding;
#[cfg(target_os = "macos")]
mod laid;
#[cfg(target_os = "macos")]
mod loupe;
#[cfg(target_os = "macos")]
mod prepare_flat;
#[cfg(target_os = "macos")]
mod prepare_passes;
#[cfg(target_os = "macos")]
mod folder;
mod folder_roll;
mod locate;
mod opening_asked;
#[cfg(target_os = "macos")]
mod menus;
#[cfg(target_os = "macos")]
mod prepared_roll;
mod projects;
mod projects_view;
mod reporting;
mod presets_editor;
mod presets_view;
#[cfg(target_os = "macos")]
mod rolling;
#[cfg(target_os = "macos")]
mod navigator;
#[cfg(target_os = "macos")]
mod new_roll;
#[cfg(target_os = "macos")]
mod script;
#[cfg(target_os = "macos")]
mod trashing;
#[cfg(target_os = "macos")]
mod settings;
#[cfg(target_os = "macos")]
mod comparing;
#[cfg(target_os = "macos")]
mod field;
mod disk_gate;
mod bar;
mod card;
mod details_band;
mod dial;
mod levels_block;
mod board;
mod copy_sheet;
mod curves_block;
mod editors;
mod mixer_block;
mod plot;
mod rail;
mod records;
mod value_face;
mod channel_tabs;
mod library_column;
mod field_events;
mod helps;
mod icons;
mod field_lines;
mod folder_rename;
mod field_steps;
#[cfg(target_os = "macos")]
mod history;
#[cfg(target_os = "macos")]
mod info;
mod bands;
mod demos;
mod empty_grid;
mod starter;
mod help_card;
mod tree_states;
mod side_info;
mod migrating;
mod unsaved;
mod instance;
#[cfg(target_os = "macos")]
mod quitting;
#[cfg(target_os = "macos")]
mod together;
#[cfg(target_os = "macos")]
mod balancing;
#[cfg(target_os = "macos")]
mod shelf;
#[cfg(target_os = "macos")]
mod shot;
mod sliding;
#[cfg(target_os = "macos")]
mod steps;
mod stock_search;
mod absent;
mod standing;
mod stock_files;
#[cfg(target_os = "macos")]
mod studio;
#[cfg(target_os = "macos")]
mod theme;
#[cfg(target_os = "macos")]
mod updating;
mod window;
#[cfg(target_os = "macos")]
mod year;

#[cfg(target_os = "macos")]
fn main() {
    window::run();
}

/// The canvas lies in an IOSurface GPUI samples in place, which only macOS has.
#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("oni-studio runs on macOS alone for now.");
}
