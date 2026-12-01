//! Paste to Roll on a roll of four hundred frames: the window answers while their sidecars are written off its
//! thread, the load bar counting them, and the paste lands as one step that Undo takes back.

use oni_app::fields::Field;
use oni_app::{Library, Told};
use oni_settings::sidecar::{self, WriteOptions};
use oni_settings::frame::RollReference;
use oni_settings::{ConversionMode, Id, PipelineSettings};
use slint::ComponentHandle;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::common;

const FRAMES: usize = 400;

fn exposure(path: &Path) -> f32 {
    Field::Exposure.knob().get(&sidecar::read(path, false).unwrap().settings)
}

pub(crate) fn a_paste_on_a_large_roll_leaves_the_window_answering() {
    let root = common::Root::new("paste-roll-large");
    let folder = root.scans();
    let roll = Id::new();
    for i in 0..FRAMES {
        let path = folder.join(format!("F{i:03}.tif"));
        common::linear_tiff(&path, 16, 12, 0.6);
        let mut s = PipelineSettings::rest(ConversionMode::Negative, false);
        s.roll_reference = Some(RollReference { id: roll, stops: [0.0; 3], black: [0.0; 3], white: [1.0; 3], base: None, median: None, awaiting_base: false });
        sidecar::write(&s, &path, WriteOptions::default()).unwrap();
    }
    let last = PathBuf::from(oni_library::paths::canonical(&folder.join(format!("F{:03}.tif", FRAMES - 1))));
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    app.edit_first();
    let open_exposure = || oni_app::store::get(ctl.state.borrow().store(), Field::Exposure);
    w.global::<oni_app::Store>().invoke_step(Field::Exposure.index(), 5);
    rig.settle();
    let copied = open_exposure();
    ctl.act(oni_app::Act::Copy);
    w.global::<oni_app::Presets>().invoke_save_confirmed();
    let rest = exposure(&last);
    assert!((copied - rest).abs() > 1e-4, "the copy differs from the roll's frames");

    // Asked, the paste hands its writes to their own thread: the window takes the next event at once.
    ctl.act(oni_app::Act::PasteToRoll);
    assert!(ctl.state.borrow().store().deferring(), "the roll's frames written off the window");
    let bar = ctl.state.borrow().load_bar().expect("the load bar");
    assert_eq!(bar.progress.map(|(_, total)| total), Some(FRAMES - 1), "the load bar counts the roll's other frames");
    let moved = open_exposure();
    w.global::<oni_app::Store>().invoke_step(Field::Exposure.index(), 5);
    assert_eq!(open_exposure(), moved, "no hand moves the open photo while its paste runs");
    w.global::<Library>().invoke_scrolled(40.0);

    // Twin: landed, the frames hold the copy, one step said, Undo takes all of it back.
    let told = w.global::<Told>();
    rig.until("the paste landed", Duration::from_secs(120), || {
        rig.pump();
        !ctl.state.borrow().store().deferring()
    });
    assert!(ctl.state.borrow().load_bar().is_none_or(|b| b.progress.map(|(_, t)| t) != Some(FRAMES - 1)), "twin: the load bar done with it");
    assert!((exposure(&last) - copied).abs() < 1e-4, "the last frame holds the copy");
    rig.until("the paste said", Duration::from_secs(10), || {
        rig.pump();
        told.get_shown()
    });
    assert_eq!(told.get_message().as_str(), format!("Settings pasted on {} photos of the roll.", FRAMES - 1));
    told.invoke_acted();
    rig.pump();
    assert!((exposure(&last) - rest).abs() < 1e-4, "Undo takes the paste back on the last frame");
}
