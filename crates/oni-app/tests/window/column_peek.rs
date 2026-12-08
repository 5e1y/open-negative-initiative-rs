//! A column folded leaves its key where it stood; folded, it peeks out of the card's side as the pointer nears
//! that side, and slides out whole once the pointer meets it.

use i_slint_backend_testing::{ElementHandle, ElementRoot};
use oni_app::{MainWindow, Pointer};
use slint::platform::WindowEvent;
use slint::{ComponentHandle, LogicalPosition};

use crate::common;
use crate::panel_bindings::opened;

/// The window's x of the first element whose accessible label starts with `prefix`.
fn key_x(w: &MainWindow, prefix: &str) -> f32 {
    let keys: Vec<ElementHandle> = w.root_element().query_descendants().match_descendants().find_all();
    let key = keys.into_iter().find(|e| e.accessible_label().is_some_and(|l| l.starts_with(prefix)));
    key.unwrap_or_else(|| panic!("a key labelled {prefix:?}")).absolute_position().x
}

fn left_of(w: &MainWindow, name: &str) -> f32 {
    ElementHandle::find_by_element_type_name(w, name).next().unwrap_or_else(|| panic!("a {name}")).absolute_position().x
}

/// The pointer where winit would put it: the window's hook publishes it, then Slint hears the move.
fn pointer(rig: &common::Rig, w: &MainWindow, x: f32, y: f32) {
    w.global::<Pointer>().set_x(x);
    w.global::<Pointer>().set_y(y);
    rig.window.dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(x, y) });
    rig.pump();
}

pub(crate) fn a_folded_column_keeps_its_key_and_peeks_as_the_pointer_nears() {
    let Some(app) = opened("column-peek") else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    pointer(rig, w, 700.0, 300.0);
    let (library, panel, card) = (key_x(w, "Hide the Library"), key_x(w, "Hide the Panel"), left_of(w, "CanvasCard"));

    ctl.act(oni_app::Act::HideLibrary);
    ctl.act(oni_app::Act::HidePanel);
    rig.settle();
    // Twin: the card under the keys did move, by the column's width.
    assert!(left_of(w, "CanvasCard") < card - 100.0, "the card spans the library's room");
    assert!((key_x(w, "Show the Library") - library).abs() < 0.5, "the library's key stays where it stood");
    assert!((key_x(w, "Show the Panel") - panel).abs() < 0.5, "the panel's key stays where it stood");

    // Far from the side, the folded library waits out of sight; near it, its edge peeks out, unrevealed.
    let side = left_of(w, "CanvasCard");
    let out = || ElementHandle::find_by_element_type_name(w, "FloatingColumn").next().map(|e| e.absolute_position().x + e.size().width - side);
    pointer(rig, w, 200.0, 300.0);
    rig.settle();
    assert_eq!(out(), None, "twin: far from the side no edge shows");
    pointer(rig, w, 40.0, 300.0);
    rig.settle();
    rig.shot("column-peek");
    let peek = out().expect("the peeking library");
    assert!(peek > 4.0 && peek < 40.0, "near the side the column's edge peeks out, {peek} points");
    assert!(!w.get_revealed_library(), "a peek is no reveal");

    // Met by the pointer, it slides out whole; back on the card, it goes.
    pointer(rig, w, 4.0, 300.0);
    assert!(w.get_revealed_library(), "the pointer at the side slides it out");
    rig.settle();
    assert!(out().expect("the revealed library") > 200.0, "revealed, the column stands whole");
    pointer(rig, w, 700.0, 300.0);
    rig.settle();
    assert!(!w.get_revealed_library() && out().is_none(), "back on the card it hides whole");
}

/// Past the card's right side stands the history's column: the pointer on it leaves the folded panel still, while
/// the pointer on the card near that side peeks it out.
pub(crate) fn the_history_beside_a_folded_panel_leaves_it_still() {
    let Some(app) = opened("history-peek") else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    pointer(rig, w, 300.0, 300.0);
    ctl.act(oni_app::Act::HidePanel);
    ctl.act(oni_app::Act::History);
    rig.settle();
    let card = ElementHandle::find_by_element_type_name(w, "CanvasCard").next().expect("the card");
    let side = card.absolute_position().x + card.size().width;
    let bar = ElementHandle::find_by_element_type_name(w, "HistoryBar").next().expect("the history's column");
    let (bar_x, bar_width) = (bar.absolute_position().x, bar.size().width);
    assert!(bar_x >= side - 0.5, "the column stands past the card's side, {bar_x} against {side}");
    let out = || ElementHandle::find_by_element_type_name(w, "FloatingColumn").next().map(|e| side - e.absolute_position().x);

    pointer(rig, w, bar_x + bar_width / 2.0, 300.0);
    rig.settle();
    assert_eq!(out(), None, "the hand on the history stirs no panel");
    assert!(!w.get_revealed_panel());
    // Twin: on the card near the same side, the panel's edge peeks out.
    pointer(rig, w, side - 20.0, 300.0);
    rig.settle();
    let peek = out().expect("the peeking panel");
    assert!(peek > 4.0 && peek < 40.0, "near the side the panel's edge peeks out, {peek} points");
}

/// The window's centre x of the key whose accessible label starts with either of `prefixes`.
fn key_centre(w: &MainWindow, prefixes: [&str; 2]) -> f32 {
    let keys: Vec<ElementHandle> = w.root_element().query_descendants().match_descendants().find_all();
    let key = keys.into_iter().find(|e| e.accessible_label().is_some_and(|l| prefixes.iter().any(|p| l.starts_with(p))));
    let key = key.unwrap_or_else(|| panic!("a key labelled {prefixes:?}"));
    key.absolute_position().x + key.size().width / 2.0
}

fn centre_of(w: &MainWindow, name: &str) -> f32 {
    let e = ElementHandle::find_by_element_type_name(w, name).next().unwrap_or_else(|| panic!("a {name}"));
    e.absolute_position().x + e.size().width / 2.0
}

/// The colour-space chip stands midway between the two column keys, a column folded or not; twin: the card's centre,
/// which a folded library moves, lies elsewhere.
pub(crate) fn the_space_chip_stays_centred_between_the_column_keys() {
    let Some(app) = opened("chip-centred") else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    pointer(rig, w, 700.0, 300.0);
    let between = || (key_centre(w, ["Hide the Library", "Show the Library"]) + key_centre(w, ["Hide the Panel", "Show the Panel"])) / 2.0;
    let off = || (centre_of(w, "SpaceChip") - between()).abs();
    assert!(off() < 0.5, "both columns shown: {} points off", off());
    ctl.act(oni_app::Act::HideLibrary);
    rig.settle();
    assert!(off() < 0.5, "the library folded: {} points off", off());
    assert!((centre_of(w, "CanvasCard") - between()).abs() > 50.0, "twin: the card's centre moved off the keys' middle");
    ctl.act(oni_app::Act::HidePanel);
    rig.settle();
    assert!(off() < 0.5, "both folded: {} points off", off());
    ctl.act(oni_app::Act::HideLibrary);
    rig.settle();
    assert!(off() < 0.5, "the panel alone folded: {} points off", off());
}
