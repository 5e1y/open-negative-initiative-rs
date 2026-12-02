//! A move owns the folder until it lands: while New Roll moves frames of the open photo's roll, a hand on the photo is
//! refused and said, so no roll write is planned on the paths it changes; once it lands, the roll's writes reach the
//! frames left beside the photo and leave alone the new roll's, which keep the gain they were moved with.

use oni_app::fields::Field;
use oni_app::{Act, Library, Told};
use oni_settings::sidecar;
use slint::ComponentHandle;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::common;

pub(crate) fn a_hand_waits_for_new_roll_and_the_roll_writes_follow_the_frames_it_moved() {
    let root = common::Root::new("move-owns-folder");
    let folder = root.scans();
    let frames: Vec<PathBuf> = ["A", "B", "C", "D"].iter().map(|n| folder.join(format!("{n}.tif"))).collect();
    for path in &frames {
        common::linear_tiff(path, 32, 24, 0.5);
    }
    common::prepared(&frames);
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let lib = w.global::<Library>();
    app.edit_first();
    rig.settle();
    let gain = || oni_app::store::get(ctl.state.borrow().store(), Field::GainRed);
    let step = || {
        w.global::<oni_app::Store>().invoke_step(Field::GainRed.index(), 3);
        rig.pump();
    };
    let red = |p: &Path| Field::GainRed.knob().get(&sidecar::read(p, false).unwrap().settings);
    // Twin: with nothing moving, the hand moves the roll's red gain.
    let rest = gain();
    step();
    let stepped = gain();
    assert!((stepped - rest).abs() > 1e-4, "twin: a hand on the photo moves its roll's gain");

    // C and D moved into a new roll, the move held in flight.
    ctl.act(Act::ToggleMode);
    rig.pump();
    std::thread::sleep(oni_app::system::double_click() + Duration::from_millis(50));
    lib.invoke_tile_clicked(2, false, false);
    lib.invoke_tile_clicked(3, true, false);
    rig.pump();
    ctl.act(Act::NewRoll);
    let confirm = w.global::<oni_app::Confirm>();
    rig.until("New Roll's confirm", Duration::from_secs(10), || confirm.get_shown());
    let waits = rig.writing.borrow_mut().take();
    let turn = oni_app::app::disk_turn();
    confirm.invoke_answered(true);
    rig.pump();
    ctl.act(Act::ToggleMode);
    rig.pump();
    assert!(ctl.state.borrow().disk_busy(), "the move runs");
    w.global::<Told>().invoke_closed();
    step();
    let told = w.global::<Told>();
    assert!((gain() - stepped).abs() < 1e-6, "a hand on the photo is refused while the move runs");
    assert!(told.get_shown() && told.get_message().contains("under way"), "the refusal is said: {}", told.get_message());
    told.invoke_closed();
    drop(turn);
    *rig.writing.borrow_mut() = waits;
    rig.pump();

    // Landed: the hand moves the gain again; B beside the photo takes it, C and D in their new roll keep theirs.
    let dated = folder.join(oni_library::roll_folder::dated(oni_settings::Date::now()));
    let moved: Vec<PathBuf> = ["C", "D"].iter().map(|n| dated.join(format!("{n}.tif"))).collect();
    assert!(moved.iter().all(|p| p.exists()), "C and D lie in the new roll");
    step();
    rig.settle();
    let now = gain();
    assert!((now - stepped).abs() > 1e-4, "the hand moves the gain once the move has landed");
    assert!((red(&frames[1]) - now).abs() < 1e-4, "B takes the roll's gain: {} against {now}", red(&frames[1]));
    for p in &moved {
        assert!((red(p) - stepped).abs() < 1e-4, "{} keeps the gain it was moved with: {} against {stepped}", p.display(), red(p));
    }
    assert!(!told.get_shown(), "no frame was left out: {}", told.get_message());
}
