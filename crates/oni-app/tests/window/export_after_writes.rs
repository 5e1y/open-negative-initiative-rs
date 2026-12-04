//! Export asked while a paste's writes on its photos wait for the disk: the surface opens once they have landed, each
//! photo on what the paste laid, never on a sidecar read before its write.

use oni_app::app::export_card;
use oni_app::fields::Field;
use oni_settings::sidecar::{self, WriteOptions};
use oni_settings::{ConversionMode, PipelineSettings};
use slint::ComponentHandle;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::common;

const FRAMES: usize = 6;

fn exposure(settings: &PipelineSettings) -> f32 {
    Field::Exposure.knob().get(settings)
}

pub(crate) fn an_export_asked_while_its_photos_are_written_opens_on_what_the_writes_laid() {
    let root = common::Root::new("export-after-writes");
    let folder = root.scans();
    let paths: Vec<PathBuf> = (0..FRAMES).map(|i| folder.join(format!("F{i}.tif"))).collect();
    for path in &paths {
        common::linear_tiff(path, 16, 12, 0.6);
        sidecar::write(&PipelineSettings::rest(ConversionMode::Negative, false), path, WriteOptions::default()).unwrap();
    }
    let paths: Vec<PathBuf> = paths.iter().map(|p| PathBuf::from(oni_library::paths::canonical(p))).collect();
    let on_disk = |p: &Path| exposure(&sidecar::read(p, false).unwrap().settings);
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    app.edit_first();
    w.global::<oni_app::Store>().invoke_step(Field::Exposure.index(), 5);
    rig.settle();
    let copied = oni_app::store::get(ctl.state.borrow().store(), Field::Exposure);
    ctl.act(oni_app::Act::Copy);
    w.global::<oni_app::Presets>().invoke_save_confirmed();
    ctl.act(oni_app::Act::ToggleMode);
    rig.settle();
    w.global::<oni_app::Bar>().invoke_act(oni_app::Act::SelectAll);
    rig.pump();

    // The paste's writes held on the disk's turn, Export asked meanwhile, as a hand asks it right after the paste.
    let waits = rig.writing.borrow_mut().take();
    let turn = oni_app::app::disk_turn();
    ctl.act(oni_app::Act::Paste);
    assert!(ctl.state.borrow().store().deferring(), "the paste's frames wait for the disk");
    ctl.act(oni_app::Act::Export);
    rig.pump();
    assert!(!export_card::card(&ctl).shown, "the surface waits for the paste's writes");
    // Twin: every photo but the open one, read now as entering read them, holds the exposure the paste replaces.
    let stale = paths.iter().filter(|p| (on_disk(p) - copied).abs() > 1e-3).count();
    assert_eq!(stale, FRAMES - 1, "the sidecars still hold what the paste replaces");
    drop(turn);
    *rig.writing.borrow_mut() = waits;
    rig.until("the export's surface", Duration::from_secs(60), || export_card::card(&ctl).shown);
    let card = export_card::card(&ctl);
    assert_eq!(card.targets.len(), FRAMES, "every photo selected");
    for t in &card.targets {
        let laid = exposure(&t.settings);
        assert!((laid - copied).abs() < 1e-4, "{} exported at {laid}, pasted {copied}", t.path.display());
    }
    drop(card);
    assert!(paths.iter().all(|p| (on_disk(p) - copied).abs() < 1e-4), "the paste written on every photo");
    ctl.leave_export();
    rig.settle();
}
