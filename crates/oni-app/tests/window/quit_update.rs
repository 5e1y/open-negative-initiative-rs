//! Every way out decides as the window's close does: an update's quit waits, the window live, for the roll's writes an
//! edit left and the info typed in the sidebar, then ends with every frame written, as closing the window does.

use oni_app::fields::Field;
use oni_app::{Act, InfoKind, Library, Store};
use oni_settings::sidecar;
use slint::ComponentHandle;
use slint::platform::WindowEvent;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::common;

pub(crate) fn an_update_quits_once_the_rolls_writes_and_the_info_typed_are_written() {
    quits("quit-update", true);
}

/// Twin: the window's close, the way out an update's quit takes.
pub(crate) fn a_close_quits_once_the_rolls_writes_and_the_info_typed_are_written() {
    quits("quit-close", false);
}

/// The roll's gain stepped while the disk's turn is held, so its writes on the other frames wait, and a camera body
/// typed and never committed; then the quit, by an update or by the window's close, and the pulse once the writes have
/// handed their landing back.
fn quits(name: &str, update: bool) {
    let root = common::Root::new(name);
    let folder = root.scans();
    let frames: Vec<PathBuf> = ["A", "B", "C"].iter().map(|n| folder.join(format!("{n}.tif"))).collect();
    for path in &frames {
        common::linear_tiff(path, 32, 24, 0.5);
    }
    common::prepared(&frames);
    // Every frame names the roll's film, so each frame's sidecar holds the roll's info.
    let film = oni_settings::Film::new("Holiday");
    for path in &frames {
        let mut settings = sidecar::read(path, false).unwrap().settings;
        settings.film = Some(film.clone());
        sidecar::write(&settings, path, sidecar::WriteOptions::default()).unwrap();
    }
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let lib = w.global::<Library>();
    app.edit_first();
    rig.settle();

    let waits = rig.writing.borrow_mut().take();
    let turn = oni_app::app::disk_turn();
    w.global::<Store>().invoke_step(Field::GainRed.index(), 3);
    rig.pump();
    let stepped = oni_app::store::get(ctl.state.borrow().store(), Field::GainRed);
    // Back in the gallery, its column laid, the body typed in the roll's info.
    ctl.act(Act::ToggleMode);
    rig.settle();
    assert_eq!(lib.get_info_kind(), InfoKind::Roll, "the column holds the roll's info");
    lib.set_camera_body("Leica M6".into());
    if update {
        ctl.quit_for_update();
    } else {
        rig.window.dispatch_event(WindowEvent::CloseRequested);
    }
    assert!(w.window().is_visible(), "the quit waits for the roll's writes, the window live");
    drop(turn);
    // The roll's writes run and hand their landing back, the loop not running: the pulse alone still waits for it.
    let carries = |path: &PathBuf| sidecar::read(path, false).is_ok_and(|r| (Field::GainRed.knob().get(&r.settings) - stepped).abs() < 1e-4);
    // Written on disk, the run's turn let go, and its landing posted to the loop.
    let handed_back = || frames[1..].iter().all(carries) && { drop(oni_app::app::disk_turn()); !rig.queue.lock().unwrap().is_empty() };
    let start = Instant::now();
    while !handed_back() {
        assert!(start.elapsed() < Duration::from_secs(30), "the roll's writes hand their landing back");
        std::thread::sleep(Duration::from_millis(5));
    }
    rig.advance(Duration::from_millis(150));
    assert!(w.window().is_visible(), "a landing handed back and not laid yet holds the quit");
    *rig.writing.borrow_mut() = waits;
    rig.until("the window goes once every write has landed", Duration::from_secs(30), || !w.window().is_visible());
    // What the process runs once its loop has ended.
    let _ = shell.last_writes();
    for path in &frames {
        let name = path.file_name().unwrap().to_string_lossy();
        let filed = sidecar::read(path, false).unwrap().settings;
        let body = filed.film.as_ref().and_then(|f| f.camera_body.clone());
        assert_eq!(body.as_deref(), Some("Leica M6"), "{name} carries the body typed");
        let red = Field::GainRed.knob().get(&filed);
        assert!((red - stepped).abs() < 1e-4, "{name} carries the roll's gain: {red} against {stepped}");
    }
}
