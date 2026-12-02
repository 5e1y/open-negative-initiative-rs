//! A roll's info typed and left in its field as the window closes reaches every frame before the process ends: the
//! drafts' rewrite runs off the window's thread and the quit waits for it, as for every gesture on the disk.

use oni_app::{InfoKind, Library};
use oni_settings::atomic::SLOW_DRIVE_MS;
use oni_settings::sidecar;
use slint::ComponentHandle;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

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

    // A body typed and never committed: closing the window writes it on every frame before it hands back.
    lib.set_camera_body("Leica M6".into());
    let _ = shell.last_writes();
    let written = bodies();
    SLOW_DRIVE_MS.store(0, Ordering::Relaxed);
    assert!(written.iter().all(|b| b.as_deref() == Some("Leica M6")), "every frame carries the draft once the window has closed: {written:?}");
}
