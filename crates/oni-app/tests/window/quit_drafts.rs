//! A roll's info typed and left in its field, or Prepare's step on screen, as the window closes reaches the disk before
//! the process ends: each written off the window's thread and the close waits for it, as for every gesture on the disk.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::{InfoKind, Library, Preparing};
use oni_settings::atomic::SLOW_DRIVE_MS;
use oni_settings::sidecar;
use slint::{ComponentHandle, Model};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use crate::common;

const FRAMES: usize = 6;
/// Each sidecar written as slowly as on a camera's card: the roll's rewrite outlasts a pump by far.
const CARD_MS: u64 = 60;

pub(crate) fn a_roll_info_typed_as_the_window_closes_reaches_every_frame() {
    let root = common::Root::new("quit-drafts");
    let folder = root.scans();
    let frames: Vec<PathBuf> = (0..FRAMES).map(|i| folder.join(format!("F{i}.tif"))).collect();
    for path in &frames {
        common::linear_tiff(path, 32, 24, 0.5);
    }
    // Every frame names the roll's film, so no folder marker holds its info: each frame's sidecar does.
    common::prepared(&frames);
    let film = oni_settings::Film::new("Holiday");
    for path in &frames {
        let mut settings = sidecar::read(path, false).unwrap().settings;
        settings.film = Some(film.clone());
        sidecar::write(&settings, path, sidecar::WriteOptions::default()).unwrap();
    }
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let lib = shell.window.global::<Library>();
    app.read(&folder);
    lib.invoke_tile_clicked(0, false, false);
    rig.settle();
    assert_eq!(lib.get_info_kind(), InfoKind::Roll, "the column shows the roll's info");
    let bodies = || frames.iter().map(|p| sidecar::read(p, false).unwrap().settings.film.and_then(|f| f.camera_body)).collect::<Vec<_>>();

    // Twin: the body committed by its own key is written off the window, so a read at once finds the frames bare.
    SLOW_DRIVE_MS.store(CARD_MS, Ordering::Relaxed);
    let waits = rig.writing.borrow_mut().take();
    lib.invoke_camera_body_committed("Leica M5".into());
    rig.pump();
    let early = bodies();
    *rig.writing.borrow_mut() = waits;
    rig.pump();
    assert!(early.iter().any(|b| b.as_deref() != Some("Leica M5")), "twin: the roll's rewrite still runs when the key hands back");
    let landed = bodies();
    assert!(landed.iter().all(|b| b.as_deref() == Some("Leica M5")), "its landing waited for, every frame carries it: {early:?}, {landed:?}");

    // A body typed and never committed: closing the window writes it on every frame before the window goes.
    lib.set_camera_body("Leica M6".into());
    rig.window.dispatch_event(slint::platform::WindowEvent::CloseRequested);
    let w = &shell.window;
    assert!(w.window().is_visible(), "the close waits for the roll's rewrite, the window live");
    rig.until("the close goes once the drafts are written", std::time::Duration::from_secs(30), || !w.window().is_visible());
    let _ = shell.last_writes();
    let written = bodies();
    SLOW_DRIVE_MS.store(0, Ordering::Relaxed);
    assert!(written.iter().all(|b| b.as_deref() == Some("Leica M6")), "every frame carries the draft once the window has closed: {written:?}");
}

/// Each draft file written this long, under the 2 s past which a disk is said not to answer.
const DRAFT_MS: u64 = 1500;

pub(crate) fn prepare_s_step_on_screen_as_the_window_closes_is_written_off_the_window_and_waited_for() {
    let root = common::Root::new("quit-prepare-draft");
    let folder = root.join("Scans");
    let names = ["A.tif", "B.tif", "C.tif"].map(String::from);
    for (name, tone) in names.iter().zip([0.8, 0.5, 0.3]) {
        common::graded_tiff(&folder.join(name), 240, 160, tone);
    }
    let Some(app) = common::launch(root).with(|o| o.require_roll = true).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let p = w.global::<Preparing>();
    shell.open_folder(&folder);
    rig.until("the folder read", Duration::from_secs(60), || ctl.state.borrow().read_done());
    let first = oni_app::app::tiles(w).into_iter().min_by_key(|t| t.index).unwrap().index;
    w.global::<Library>().invoke_tile_clicked(first, false, false);
    rig.until("the film step in the sidebar", Duration::from_secs(30), || p.get_staged() && p.get_cells().row_count() == 3);
    rig.until("every frame read", Duration::from_secs(30), || p.get_capture() == 0);
    rig.settle();
    common::click(rig, w, common::the(w, Role::Button, "PREPARE ROLL").middle());
    rig.until("the window step", Duration::from_secs(10), || p.get_shown() && p.get_step() == 1);
    let at = PathBuf::from(oni_library::paths::canonical(&folder));
    let drafted = || oni_settings::prepare::read(&at).pop().is_some_and(|d| d.step == "window");
    rig.until("the step in the draft", Duration::from_secs(10), drafted);
    // The draft taken away, so only the close's write lays it again.
    oni_settings::prepare::write(&at, &names, None).unwrap();

    SLOW_DRIVE_MS.store(DRAFT_MS, Ordering::Relaxed);
    let began = Instant::now();
    rig.window.dispatch_event(slint::platform::WindowEvent::CloseRequested);
    let held = began.elapsed();
    assert!(held < Duration::from_millis(DRAFT_MS / 2), "the close hands the draft to its thread and returns: {held:?}");
    assert!(w.window().is_visible(), "the close waits for the draft, the window live");
    rig.until("the close goes once the draft is written", Duration::from_secs(30), || !w.window().is_visible());
    let _ = shell.last_writes();
    SLOW_DRIVE_MS.store(0, Ordering::Relaxed);
    assert!(drafted(), "the step on screen is in the draft before the process ends");
}
