//! Paste to Roll on a photo that takes no edit lays nothing and says why: a read-only photo, its sidecar from a newer
//! format, is refused aloud, and nothing it never pasted is counted or written.

use oni_app::fields::Field;
use oni_app::{Act, Library, Told};
use oni_settings::sidecar;
use slint::ComponentHandle;
use std::time::Duration;

use crate::common;

pub(crate) fn paste_to_roll_on_a_read_only_photo_says_why_and_lays_nothing() {
    let root = common::Root::new("paste-refused");
    let folder = root.scans();
    let (a, b, c) = (folder.join("A.tif"), folder.join("B.tif"), folder.join("C.tif"));
    for path in [&a, &b, &c] {
        common::linear_tiff(path, 32, 24, 0.5);
    }
    common::prepared(&[&a, &b]);
    // A sidecar from a newer format: C opens read-only.
    std::fs::write(sidecar::url_for(&c), r#"{"version": 999}"#).unwrap();
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let (lib, told) = (w.global::<Library>(), w.global::<Told>());
    app.read(&folder);
    let tile = |name: &str| oni_app::app::tiles(w).iter().find(|t| t.caption == name).map(|t| t.index).expect("the tile");
    let renders = ctl.state.borrow().renders();
    lib.invoke_tile_opened(tile("A"));
    rig.until("A rendered", Duration::from_secs(60), || ctl.state.borrow().renders() > renders);
    w.global::<oni_app::Store>().invoke_step(Field::Exposure.index(), 5);
    rig.settle();
    ctl.act(Act::Copy);
    w.global::<oni_app::Presets>().invoke_save_confirmed();
    rig.settle();
    assert!(ctl.state.borrow().store().has_copied_settings(), "A's settings copied");
    let exposure = |p: &std::path::Path| Field::Exposure.knob().get(&sidecar::read(p, false).unwrap().settings);
    let b_before = exposure(&b);

    let renders = ctl.state.borrow().renders();
    lib.invoke_tile_opened(tile("C"));
    rig.until("C rendered", Duration::from_secs(60), || ctl.state.borrow().renders() > renders);
    assert!(w.global::<oni_app::Canvas>().get_read_only(), "C opens read-only");
    told.invoke_closed();
    ctl.act(Act::PasteToRoll);
    rig.settle();
    assert!(told.get_shown() && told.get_message().contains("read-only"), "the refusal says why: {}", told.get_message());
    assert_eq!(exposure(&b), b_before, "nothing written beside it");
    told.invoke_closed();

    // Twin: on A, which takes edits, the same paste is not refused.
    let renders = ctl.state.borrow().renders();
    lib.invoke_tile_opened(tile("A"));
    rig.until("A rendered again", Duration::from_secs(60), || ctl.state.borrow().renders() > renders);
    ctl.act(Act::PasteToRoll);
    rig.settle();
    assert!(!told.get_message().contains("read-only") || !told.get_shown(), "twin: a photo taking edits is not refused");
}
