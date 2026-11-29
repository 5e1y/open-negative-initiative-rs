//! Film Base: a negative's roll prepared now opens on the Film Base block, first in the Colour tab, every other colour
//! block locked; its Pick key arms the photo, the loupe under the pointer, and the next click lays the bare film on
//! every frame of the roll, folds the block and frees the rest. A roll prepared before keeps the block open and free.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::{App, Bar, Canvas, Library, PanelState, Preparing};
use oni_settings::frame::RollReference;
use oni_settings::sidecar::{self, WriteOptions};
use oni_settings::{ConversionMode, Id, PipelineSettings};
use slint::platform::WindowEvent;
use slint::{ComponentHandle, LogicalPosition, Model};
use std::path::Path;
use std::time::Duration;

use crate::common;

/// The Colour block's title: the tab bears the same word above it.
fn colour_title(w: &oni_app::MainWindow) -> common::Placed {
    common::placed(w, Role::Text, "Colour").into_iter().max_by(|a, b| a.y.total_cmp(&b.y)).expect("the Colour block's title")
}

fn reference_of(path: &str) -> Option<RollReference> {
    sidecar::read(Path::new(path), false).ok()?.settings.roll_reference
}

pub(crate) fn a_roll_prepared_without_its_base_waits_on_its_pick_and_one_pick_lays_it_on_the_whole_roll() {
    let root = common::Root::new("film-base");
    let (fresh, old) = (root.join("Scans").join("New"), root.join("Scans").join("Old"));
    for (i, name) in ["A.tif", "B.tif", "C.tif"].iter().enumerate() {
        common::graded_tiff(&fresh.join(name), 300, 200, 0.8 - 0.2 * i as f32);
    }
    // A roll prepared before the Film Base block: measured, no base, none awaited.
    let id = Id::new();
    for name in ["D.tif", "E.tif"] {
        common::graded_tiff(&old.join(name), 300, 200, 0.5);
        let mut s = PipelineSettings::rest(ConversionMode::Negative, false);
        s.roll_reference = Some(RollReference { id, stops: [0.0; 3], black: [0.1; 3], white: [0.7; 3], base: None, median: None, awaiting_base: false });
        sidecar::write(&s, Path::new(&oni_library::paths::canonical(&old.join(name))), WriteOptions::default()).unwrap();
    }
    let path = |n: &str| oni_library::paths::canonical(&fresh.join(n));
    let scans = root.join("Scans");
    let Some(launched) = common::launch(root).with(|o| o.require_roll = true).show() else { return };
    let common::App { rig, shell, .. } = &launched;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let (lib, p, panel, canvas) = (w.global::<Library>(), w.global::<Preparing>(), w.global::<PanelState>(), w.global::<Canvas>());
    shell.open_folder(&scans);
    rig.until("the folder read", Duration::from_secs(60), || ctl.state.borrow().read_done() && ctl.state.borrow().photos() == 5);
    rig.settle();
    let index = |name: &str| ctl.state.borrow().order().iter().position(|p| p.ends_with(name)).unwrap_or_else(|| panic!("{name}")) as i32;

    // Prepare walks a negative's roll from its film to its window: its base is no step of its own.
    lib.invoke_tile_clicked(index("A.tif"), false, false);
    rig.pump();
    w.global::<Bar>().invoke_act(oni_app::Act::PrepareRoll);
    rig.until("the roll's surface", Duration::from_secs(30), || p.get_shown() && p.get_cells().row_count() == 3);
    rig.until("every frame read", Duration::from_secs(30), || p.get_capture() == 0);
    rig.settle();
    let tab = |name: &str| !common::placed(w, Role::Tab, name).is_empty();
    assert!(tab("Film Type") && tab("Window") && !tab("Base"), "a negative's roll walks its film and its window");
    p.invoke_step_picked(1);
    rig.until("every frame placed", Duration::from_secs(30), || p.get_readouts().row_data(4).is_some_and(|r| r.ends_with(" / 3")));
    p.invoke_advance();
    let advice = w.global::<oni_app::Advice>();
    rig.until("the measure landed", Duration::from_secs(120), || !p.get_shown() || advice.get_shown());
    assert!(!advice.get_shown(), "{}: {}", advice.get_title(), advice.get_message());
    assert!(!w.global::<App>().get_gallery(), "the editor opens once measured");
    panel.set_tab(oni_app::PanelTab::Color);
    panel.invoke_tab_picked(oni_app::PanelTab::Color);
    rig.until("the frame shown", Duration::from_secs(60), || canvas.get_status().contains(" × ") && panel.get_base_shown());
    rig.settle();

    // The roll waits on its base: the block open and first, every frame awaiting, the colour locked.
    assert!(panel.get_base_awaited() && !panel.get_base_folded(), "the block open");
    assert!(!canvas.get_picking_base() && !panel.get_base_armed(), "the photo picks nothing until the key arms it");
    for n in ["B.tif", "C.tif"] {
        assert!(reference_of(&path(n)).is_some_and(|r| r.awaiting_base && r.base.is_none()), "{n} awaits its base");
    }
    let base_title = common::the(w, Role::Text, "Film Base");
    let colour = colour_title(w);
    assert!(base_title.y < colour.y, "Film Base first: {base_title:?} over {colour:?}");
    let temperature = || !common::placed(w, Role::Slider, "Temperature").is_empty();
    assert!(temperature());
    common::click(rig, w, colour.middle());
    rig.settle();
    assert!(temperature(), "a locked block takes no click: its title folds nothing");
    println!("shot {}", rig.shot("film-base-open").display());

    // Unarmed, a click on the photo picks nothing; Pick lights its key and arms the photo, Escape lets it go.
    let pick_key = || common::the(w, Role::Button, "PICK FILM BASE").middle();
    let frame = canvas.get_frame_x() + canvas.get_frame_width() * 0.5;
    canvas.invoke_base_picked(frame, canvas.get_frame_y() + canvas.get_frame_height() * 0.5);
    rig.settle();
    assert!(!panel.get_base_picked(), "twin: no pick without the key");
    common::click(rig, w, pick_key());
    rig.settle();
    assert!(panel.get_base_armed() && canvas.get_picking_base(), "the key lit, the photo picking");
    assert!(panel.get_base_key_height() > 0.0 && panel.get_base_key_y() > 0.0, "the keycap published where the pick's tab meets it");
    rig.key("\u{1b}");
    rig.settle();
    assert!(!panel.get_base_armed() && !canvas.get_picking_base(), "Escape lets the pick go");
    common::click(rig, w, pick_key());
    rig.settle();
    common::click(rig, w, pick_key());
    rig.settle();
    assert!(!panel.get_base_armed(), "the key pressed again lets it go");
    common::click(rig, w, pick_key());
    rig.settle();
    // The loupe follows the pointer the hand moves over the picture, no button held, centred on it, the canvas's
    // pixels under it; twins, off the picture or the pick let go, no loupe.
    let corner = (w.global::<oni_app::Flight>().get_canvas_x(), w.global::<oni_app::Flight>().get_canvas_y());
    let hover = |(x, y): (f32, f32)| {
        rig.window.dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(corner.0 + x, corner.1 + y) });
        rig.pump();
    };
    let on = |(x, y): (f32, f32)| canvas.get_loupe_shown() && (canvas.get_loupe_x() - x).abs() < 0.5 && (canvas.get_loupe_y() - y).abs() < 0.5;
    let at = (canvas.get_picture_x() + canvas.get_picture_width() * 0.5, canvas.get_picture_y() + canvas.get_picture_height() * 0.5);
    let entered = (at.0 - 40.0, at.1 - 30.0);
    hover(entered);
    assert!(on(entered), "the loupe on the pointer entering the picture: {:?}", (canvas.get_loupe_x(), canvas.get_loupe_y()));
    hover(at);
    let cut: Vec<i32> = canvas.get_loupe_cut().iter().collect();
    assert!(on(at) && cut[2] > 0 && cut[3] > 0, "the loupe follows the pointer: {cut:?} at {:?}", (canvas.get_loupe_x(), canvas.get_loupe_y()));
    assert!(!on(entered), "twin: the loupe left where the pointer entered");
    println!("shot {}", rig.shot("film-base-armed").display());
    hover((1.0, 1.0));
    assert!(!canvas.get_loupe_shown(), "twin: off the picture, no loupe");
    rig.key("\u{1b}");
    rig.settle();
    hover(at);
    assert!(!canvas.get_picking_base() && !canvas.get_loupe_shown(), "twin: the pick let go, no loupe over the picture");
    common::click(rig, w, pick_key());
    rig.settle();
    // One click on the picture lays the bare film on every frame of the roll, as one step, and folds the block.
    canvas.invoke_base_picked(at.0, at.1);
    rig.until("the base laid", Duration::from_secs(60), || panel.get_base_picked());
    rig.settle();
    let open = ctl.state.borrow().store().settings().roll_reference.clone().expect("the open frame's roll");
    assert!(open.base.is_some() && !open.awaiting_base, "the open frame stands on its base");
    rig.until("the roll's frames written", Duration::from_secs(10), || ["B.tif", "C.tif"].iter().all(|n| reference_of(&path(n)).is_some_and(|r| r.base.is_some())));
    for n in ["B.tif", "C.tif"] {
        let r = reference_of(&path(n)).unwrap();
        assert!(r.id == open.id && r.base == open.base && r.black == open.black && !r.awaiting_base, "{n} on the same base: {r:?}");
    }
    assert!(panel.get_base_folded() && !panel.get_base_summary().is_empty() && !canvas.get_picking_base(), "folded on its pick");
    println!("shot {}", rig.shot("film-base-folded").display());
    // Twin of the lock: the same click on the colour's title folds it now, and opens it again.
    common::click(rig, w, colour_title(w).middle());
    rig.settle();
    assert!(!temperature(), "the colour free once the base is picked");
    common::click(rig, w, colour_title(w).middle());
    rig.settle();
    // Opened again by the hand, its key arms the pick again.
    panel.invoke_base_fold_toggled(false);
    rig.settle();
    assert!(!panel.get_base_folded() && !canvas.get_picking_base(), "reopened, unarmed");
    common::click(rig, w, pick_key());
    rig.settle();
    assert!(canvas.get_picking_base(), "reopened, the key arms the photo again");
    // The pick read the open photo on the roll it laid and gave it Settings' balance, Auto Warm, in the same step; the
    // roll's other frames are read as they open. Twin: picked again, the open photo keeps its choice on its new reading.
    let balanced = |n: &str| sidecar::read(Path::new(&path(n)), false).ok().and_then(|l| l.settings.balance_mode).is_some();
    let choice = || ctl.state.borrow().store().settings().auto_balance_mode();
    assert_eq!(choice(), Some(oni_core::balance::Auto::Warm), "the open photo on Warm with its base");
    assert!(!balanced("B.tif") && !balanced("C.tif"), "the others' colour waits on their opening");
    w.global::<oni_app::AppSettings>().invoke_auto_balance_picked(5);
    canvas.invoke_base_picked(at.0, at.1);
    rig.until("the base picked again", Duration::from_secs(120), || panel.get_base_folded());
    rig.settle();
    assert_eq!(choice(), Some(oni_core::balance::Auto::Warm), "a choice laid stays the photo's, whatever Settings holds");
    assert!(!balanced("B.tif") && !balanced("C.tif"));
    w.global::<oni_app::AppSettings>().invoke_auto_balance_picked(4);

    // A roll prepared before: the block open, nothing locked.
    lib.invoke_tile_opened(index("D.tif"));
    rig.until("D open", Duration::from_secs(30), || ctl.state.borrow().open_path().is_some_and(|o| o.ends_with("D.tif")));
    rig.until("its block", Duration::from_secs(30), || panel.get_base_shown());
    rig.settle();
    assert!(!panel.get_base_awaited() && !panel.get_base_folded() && !panel.get_base_picked(), "open, its colour free");
    common::click(rig, w, colour_title(w).middle());
    rig.settle();
    assert!(!temperature(), "an older roll's colour takes the hand");
    common::click(rig, w, colour_title(w).middle());
}
