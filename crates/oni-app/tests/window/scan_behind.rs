//! A strip's scan leaves its sheet once its first frame is saved: that frame is edited while the others come, the
//! status bar showing the scan, and its end is told without covering the hand's work.

use i_slint_backend_testing::AccessibleRole;
use oni_app::fields::Field;
use oni_app::{Act, App, Confirm, ScanStage, Scanning, Store, Told};
use slint::ComponentHandle;
use slint::platform::{Key, WindowEvent};
use std::sync::Arc;
use std::time::Duration;

use crate::common;
use crate::scanning::Simulated;

pub(crate) fn a_first_frame_is_edited_while_the_others_are_scanned_behind_it() {
    let root = common::Root::new("scan-behind");
    let home = root.join("Scans");
    common::graded_tiff(&home.join("Old.tif"), 96, 64, 0.7);
    let scanner = Arc::new(Simulated::default());
    let (turn, turns) = std::sync::mpsc::channel();
    *scanner.turns.lock().unwrap() = Some(turns);
    let line = |w: &oni_app::MainWindow| w.global::<oni_app::Canvas>().get_status();
    let Some(app) = common::launch(root).with(move |o| o.scanners = scanner).size(1100, 680).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let (s, confirm, told) = (w.global::<Scanning>(), w.global::<Confirm>(), w.global::<Told>());
    let limit = Duration::from_secs(60);
    let stop = || common::placed(w, AccessibleRole::Button, "Stop");
    shell.open_folder(&home);
    rig.until("the folder read", limit, || ctl.state.borrow().read_done());
    ctl.act(Act::ScanFilm);
    rig.until("the scanner found", limit, || s.get_ready());
    s.invoke_named("Roll".into());
    s.invoke_started();
    rig.until("the frames", limit, || s.get_stage() == ScanStage::Review);
    s.invoke_reviewed();
    rig.until("the first frame's scan", limit, || s.get_message().contains("frame 1"));
    // Twin: with no scan to edit yet the sheet stays, and nothing hides it.
    s.invoke_hidden();
    assert!(s.get_shown() && !s.get_behind());

    turn.send(()).unwrap();
    rig.until("the sheet gone", limit, || !s.get_shown());
    rig.until("the second frame's scan", limit, || s.get_message().contains("frame 2"));
    rig.until("the first scan listed", limit, || ctl.state.borrow().read_done() && ctl.state.borrow().order().len() == 1);
    rig.settle();
    rig.shot("scan-behind-gallery");
    assert!(s.get_behind() && stop().len() == 1, "the status bar shows the scan and its Stop");

    // The first frame opened, the second lands: the editor stays on the first.
    let first = ctl.state.borrow().order()[0].clone();
    rig.key("\r");
    rig.until("the first frame open", limit, || ctl.state.borrow().open_path() == Some(first.as_str()));
    rig.until("its place on the roll", limit, || line(w).contains("Frame 1 of 1"));
    turn.send(()).unwrap();
    rig.until("the second scan listed", limit, || ctl.state.borrow().read_done() && ctl.state.borrow().order().len() == 2);
    rig.until("the third frame's scan", limit, || s.get_message().contains("frame 3"));
    rig.settle();
    rig.shot("scan-behind-editor");
    assert!(!w.global::<App>().get_gallery() && !s.get_shown() && stop().len() == 1);
    assert_eq!(ctl.state.borrow().open_path(), Some(first.as_str()));
    // Its place counts the one that came, and the arrows walk to it and back.
    assert!(line(w).contains("Frame 1 of 2"), "{}", line(w));
    let (right, left): (slint::SharedString, slint::SharedString) = (Key::RightArrow.into(), Key::LeftArrow.into());
    rig.key(&right);
    rig.until("the second frame open", limit, || ctl.state.borrow().open_path().is_some_and(|p| p.ends_with("Roll 02.tif")));
    rig.key(&left);
    rig.until("the first frame again", limit, || ctl.state.borrow().open_path() == Some(first.as_str()));

    // The scan's own key brings its sheet back, and leaves it again.
    ctl.act(Act::ScanFilm);
    rig.settle();
    rig.shot("scan-behind-back");
    assert!(s.get_shown() && s.get_stage() == ScanStage::Working);
    common::click(rig, w, common::the(w, AccessibleRole::Button, "Continue in Background").middle());
    rig.settle();
    assert!(!s.get_shown() && s.get_behind());

    // Quitting asks first, as it would cut the scan short.
    rig.window.dispatch_event(WindowEvent::CloseRequested);
    rig.settle();
    assert!(confirm.get_shown() && confirm.get_title() == "A scan is under way" && confirm.get_message().contains("2 of 3"), "{}", confirm.get_message());
    confirm.invoke_answered(false);
    rig.settle();

    // Settings that cannot be written, a folder in their file's place, ask first and still name the scan.
    let sidecar = oni_settings::sidecar::url_for(std::path::Path::new(&first));
    let (g, field) = (w.global::<Store>(), Field::Exposure.index());
    g.invoke_press(field, false);
    g.invoke_drag(field, 30.0, 300.0, false);
    g.invoke_release(field);
    let _ = std::fs::remove_file(&sidecar);
    std::fs::create_dir(&sidecar).unwrap();
    rig.window.dispatch_event(WindowEvent::CloseRequested);
    let (title, message) = (confirm.get_title(), confirm.get_message());
    std::fs::remove_dir(&sidecar).unwrap();
    assert!(title == "Your latest settings could not be saved" && message.contains("2 of 3"), "{title}: {message}");
    rig.settle();
    rig.shot("scan-behind-unsaved");
    confirm.invoke_answered(false);
    rig.settle();

    // Its end is told over the editor, its sheet only where the hand asks for it.
    turn.send(()).unwrap();
    rig.until("the end told", limit, || told.get_shown());
    rig.settle();
    rig.shot("scan-behind-told");
    assert!(told.get_title() == "The Strip Is Scanned" && told.get_message().contains("3 scans") && told.get_message().contains("Dust"), "{}", told.get_message());
    assert!(!s.get_shown() && !s.get_behind() && stop().is_empty());
    assert_eq!(ctl.state.borrow().open_path(), Some(first.as_str()));
    common::click(rig, w, common::the(w, AccessibleRole::Button, "Open Scan Film").middle());
    rig.settle();
    assert!(s.get_shown() && s.get_stage() == ScanStage::Finished, "the end is there to eject the film or go on");
    assert!(!told.get_shown(), "told once, on the sheet itself");
    s.invoke_closed();
    // Twin: seen once, the next time is a new roll.
    ctl.act(Act::ScanFilm);
    assert!(s.get_stage() == ScanStage::Setup);
}
