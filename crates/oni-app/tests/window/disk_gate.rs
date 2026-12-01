//! A measure landing while another disk gesture runs, a move to the ONI Trash held on the disk's turn, waits for it,
//! then lands whole: neither gesture loses its write.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::{Act, Library, Preparing};
use oni_settings::prepare::{Draft, Mark};
use oni_settings::{ConversionMode, Id, sidecar};
use slint::{ComponentHandle, Model};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::common;

pub(crate) fn a_measure_landing_during_a_move_to_the_oni_trash_waits_for_it_and_both_land() {
    let root = common::Root::new("disk-gate");
    let folder = root.join("Scans");
    for (name, tone) in [("A.tif", 0.8), ("B.tif", 0.5), ("C.tif", 0.3)] {
        common::graded_tiff(&folder.join(name), 240, 160, tone);
    }
    let frames = ["A.tif", "B.tif", "C.tif"].map(|n| (n.to_string(), Mark { ticked: true })).into();
    let draft = Draft {
        id: Id::new(),
        step: "window".into(),
        film: ConversionMode::Negative,
        stock: None,
        capture: "camera".into(),
        pass_order: None,
        pass_offset: None,
        flat_field: None,
        window: None,
        frames,
    };
    let names: Vec<String> = ["A.tif", "B.tif", "C.tif"].map(String::from).into();
    oni_settings::prepare::write(Path::new(&oni_library::paths::canonical(&folder)), &names, Some(&draft)).unwrap();
    let canonical = |n: &str| PathBuf::from(oni_library::paths::canonical(&folder.join(n)));
    let read = |n: &str| sidecar::read(&canonical(n), false).ok();
    let Some(app) = common::launch(root).with(|o| o.require_roll = true).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w, p) = (shell.ctl.clone(), &shell.window, shell.window.global::<Preparing>());
    shell.open_folder(&folder);
    rig.until("the folder read", Duration::from_secs(60), || ctl.state.borrow().read_done());
    let first = oni_app::app::tiles(w).into_iter().min_by_key(|t| t.index).unwrap().index;
    w.global::<Library>().invoke_tile_clicked(first, false, false);
    rig.pump();
    w.global::<oni_app::App>().invoke_menu(Act::PrepareRoll);
    rig.until("the roll's surface", Duration::from_secs(30), || p.get_shown() && p.get_cells().row_count() == 3);
    rig.until("the draft resumed on the window", Duration::from_secs(60), || p.get_step() == 1 && p.get_action_enabled());
    rig.settle();

    // The measure under way, its frames' decodes held; then a move to the ONI Trash, held on the disk's turn.
    let decodes = [oni_app::decode_gate::slot(), oni_app::decode_gate::slot()];
    common::click(rig, w, common::the(w, Role::Button, "PREPARE ROLL").middle());
    let waits = rig.writing.borrow_mut().take();
    let turn = oni_app::app::disk_turn();
    ctl.act(Act::Remove);
    assert!(ctl.state.borrow().disk_busy(), "the move to the ONI Trash runs");
    drop(decodes);
    // The measure lands meanwhile and waits: none of the roll's writes starts beside the move.
    for _ in 0..120 {
        rig.pump();
        assert!(!ctl.state.borrow().store().deferring(), "the roll's writes wait for the move");
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(read("A.tif").is_some_and(|l| l.trashed_at.is_none()), "the move still held");
    drop(turn);
    *rig.writing.borrow_mut() = waits;
    rig.until("the roll prepared", Duration::from_secs(120), || {
        rig.pump();
        !p.get_shown() && !ctl.state.borrow().disk_busy()
    });
    let a = read("A.tif").expect("A's sidecar");
    // Twin: the trash's mark survives the roll's writes, each read after the move wrote it.
    assert!(a.trashed_at.is_some() && a.settings.roll_reference.is_some(), "A in the ONI Trash and measured with the roll");
    assert!(read("B.tif").is_some_and(|l| l.settings.roll_reference.is_some()), "B measured with the roll");
}
