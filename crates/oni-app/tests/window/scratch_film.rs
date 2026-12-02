//! The clear film of a black and white roll with no film base, picked in Scratches: it serves the whole roll, changes
//! no pixel and no balance, and its one step is undone.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::{Act, Canvas, Library, PanelState, PanelTab, Scratches};
use oni_settings::frame::RollReference;
use oni_settings::sidecar::{self, WriteOptions};
use oni_settings::{ConversionMode, Id, PipelineSettings, SourceEncoding};
use slint::{ComponentHandle, Model};
use std::time::Duration;

use crate::common;
use crate::scratches::{HIGH, WIDE, film_above, row};

/// The rows of bare film along the scan's foot.
const CLEAR: u32 = 90;

pub(crate) fn a_black_and_white_roll_with_no_base_picks_its_clear_film_in_the_tool_alone() {
    let root = common::Root::new("scratch-film");
    let (folder, caches) = (root.scans(), root.caches());
    let roll = RollReference { id: Id::new(), stops: [0.0; 3], black: [0.15; 3], white: [0.7; 3], base: None, median: None, awaiting_base: false };
    let rest = PipelineSettings::rest(ConversionMode::Monochrome, false);
    let settings = PipelineSettings { source_encoding: Some(SourceEncoding::Linear), ..oni_core::balance::written(&roll, &rest) };
    // Three channels apart, as a scanner's are: one grey for the three would be wrong on two of them.
    let base = [0.5, 0.4, 0.3];
    for name in ["A.tif", "B.tif"] {
        film_above(&folder.join(name), base, WIDE, CLEAR);
        sidecar::write(&settings, &folder.join(name), WriteOptions::default()).unwrap();
    }
    // SAFETY: set before any thread of this process reads it; the patches land in the check's own folder.
    unsafe { std::env::set_var("ONI_CACHES", &caches) };
    let Some(app) = common::launch(root).show() else { return };
    app.lays_patches();
    let common::App { rig, shell, .. } = &app;
    let ctl = shell.ctl.clone();
    let w = &shell.window;
    let (lib, c, t) = (w.global::<Library>(), w.global::<Canvas>(), w.global::<Scratches>());
    app.read(&folder);
    let open = |tile: i32| {
        lib.invoke_tile_clicked(tile, false, false);
        lib.invoke_tile_clicked(tile, false, false);
        rig.until("the photo on the canvas", Duration::from_secs(120), || ctl.state.borrow().placed().is_some());
        rig.settle();
        ctl.act(Act::Scratches);
        rig.settle();
    };
    let saved = || ctl.state.borrow().store().settings().clone();
    let on_disk = |name: &str| sidecar::read(&folder.join(name), false).unwrap().settings;
    let tool = || w.global::<PanelState>().get_tab() == PanelTab::Scratches;
    let corner = (w.global::<oni_app::Flight>().get_canvas_x(), w.global::<oni_app::Flight>().get_canvas_y());
    let click = |x: f64, y: f64| {
        let (px, py, pw, ph) = (c.get_picture_x(), c.get_picture_y(), c.get_picture_width(), c.get_picture_height());
        common::click(rig, w, (corner.0 + px + pw * (x / f64::from(WIDE)) as f32, corner.1 + py + ph * (y / f64::from(HIGH)) as f32));
    };
    let key = || common::click(rig, w, common::the(w, Role::Button, "PICK CLEAR FILM").middle());
    let pixels = || c.get_frame().to_rgba8().expect("a photo on the canvas").as_bytes().to_vec();
    let clear = f64::from(HIGH - CLEAR / 2);

    // How far a picture stands from another: its worst value and its mean, each render's dither being its own.
    let off = |a: &[u8], b: &[u8]| {
        let mean = |v: &[u8]| v.iter().map(|x| f64::from(*x)).sum::<f64>() / v.len() as f64;
        (a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0), (mean(a) - mean(b)).abs())
    };
    let dithered = |a: &[u8], b: &[u8]| a.len() == b.len() && off(a, b).0 <= 2 && off(a, b).1 < 0.02;

    open(0);
    let (before, neighbour, seen) = (saved(), on_disk("B.tif"), pixels());
    assert!(t.get_film_asked() && !t.get_film_picked() && t.get_note().contains("clear film"), "{}", t.get_note());
    click(700.0, row(700.0));
    rig.settle();
    assert!(!t.get_found() && saved() == before, "no clear film, nothing looked for");

    // Escape lets the armed pick go and stays in the tool.
    key();
    assert!(t.get_film_armed());
    rig.key("\u{1b}");
    assert!(!t.get_film_armed() && tool() && saved() == before);

    // Twin: the smallest Exposure step is more than the dither, and undone it is no more.
    w.global::<oni_app::Store>().invoke_step(oni_app::fields::Field::Exposure.index(), 1);
    rig.until("the step on the photo", Duration::from_secs(30), || !dithered(&pixels(), &seen));
    ctl.act(Act::Undo);
    rig.until("the step undone", Duration::from_secs(30), || dithered(&pixels(), &seen));
    assert_eq!(saved(), before);

    key();
    rig.settle();
    println!("shot {}", rig.shot("scratch_film_armed").display());
    click(700.0, clear);
    rig.until("the clear film picked", Duration::from_secs(60), || t.get_film_picked());
    let light = saved().clear_film.expect("the clear film's light");
    assert!(light.iter().zip(base).all(|(l, b)| (l / b - 1.0).abs() < 0.03), "{light:?} for {base:?}");
    // Twin: one grey for the three channels would be off on two of them.
    let grey = light.iter().sum::<f32>() / 3.0;
    assert!(base.iter().filter(|b| (grey / **b - 1.0).abs() > 0.03).count() >= 2);
    rig.settle();
    rig.settle();
    println!("shot {}", rig.shot("scratch_film_picked").display());
    let without = |s: PipelineSettings| PipelineSettings { clear_film: None, ..s };
    assert_eq!(without(saved()), before, "nothing else changed");
    assert!(dithered(&pixels(), &seen), "no pixel moved past the dither: {:?}", off(&pixels(), &seen));
    rig.until("the next photo's pick on the disk", Duration::from_secs(30), || on_disk("B.tif").clear_film.is_some());
    assert_eq!((on_disk("B.tif").clear_film, without(on_disk("B.tif"))), (Some(light), neighbour), "the roll's other photo: its pick alone");

    // The scratch is found and repaired, its base the pick's.
    click(700.0, row(700.0));
    rig.until("the scratch found", Duration::from_secs(60), || t.get_found());
    common::click(rig, w, common::the(w, Role::Button, "REPAIR").middle());
    rig.until("its patches", Duration::from_secs(60), || t.get_rows().row_count() == 1 && t.get_rows().iter().all(|r| !r.pending && !r.failed));
    assert_eq!(saved().scratches[0].base, light);
    rig.until("the repair on the photo", Duration::from_secs(30), || off(&pixels(), &seen).0 > 20);

    // Each is a step of its own: the repair undone, then the pick.
    ctl.act(Act::Undo);
    assert_eq!((saved().scratches.len(), saved().clear_film), (0, Some(light)));
    ctl.act(Act::Undo);
    rig.until("the pick undone", Duration::from_secs(30), || !t.get_film_picked());
    assert_eq!(saved(), before);
    ctl.act(Act::Redo);
    rig.until("the pick again", Duration::from_secs(30), || t.get_film_picked());

    // The next photo asks for no pick of its own.
    ctl.act(Act::ToggleMode);
    std::thread::sleep(oni_app::system::double_click() + Duration::from_millis(50));
    open(1);
    assert!(t.get_film_picked() && saved().clear_film == Some(light));
    click(700.0, row(700.0));
    rig.until("the next photo's scratch found", Duration::from_secs(60), || t.get_found());
}
