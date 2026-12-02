//! A balance measured while New Roll moves its photos lands where they now lie: its landing waits for the move, then
//! writes the frames in the new roll, and leaves no sidecar where they were.

use oni_app::{Act, Choice, Confirm, Library, PanelState};
use oni_settings::sidecar;
use slint::ComponentHandle;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::common;

pub(crate) fn a_balance_measured_while_new_roll_moves_its_photos_lands_in_the_new_roll() {
    let root = common::Root::new("balance-follows-move");
    let folder = root.join("Scans");
    for (n, tone) in [("A.tif", 0.8), ("B.tif", 0.6), ("C.tif", 0.4)] {
        common::graded_tiff(&folder.join(n), 120, 80, tone);
    }
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let (lib, panel, confirm) = (w.global::<Library>(), w.global::<PanelState>(), w.global::<Confirm>());
    app.read(&folder);
    let canonical = |p: &Path| PathBuf::from(oni_library::paths::canonical(p));
    let balanced = |p: &Path| sidecar::read(&canonical(p), false).is_ok_and(|l| l.settings.balance_filters.is_some());
    let tile = |n: &str| oni_app::app::tiles(w).into_iter().find(|t| t.caption == n).unwrap().index;
    lib.invoke_tile_clicked(tile("A"), false, false);
    lib.invoke_tile_clicked(tile("B"), false, true);
    rig.settle();

    // The press measures A and B, their decodes held; meanwhile New Roll moves them, held on the disk's turn.
    let decodes = [oni_app::decode_gate::slot(), oni_app::decode_gate::slot()];
    ctl.act(Act::AutoBalance);
    w.global::<Choice>().invoke_chosen(0);
    rig.until("the key held", Duration::from_secs(30), || panel.get_balancing());
    ctl.act(Act::NewRoll);
    rig.until("New Roll's confirm", Duration::from_secs(10), || confirm.get_shown());
    let waits = rig.writing.borrow_mut().take();
    let turn = oni_app::app::disk_turn();
    confirm.invoke_answered(true);
    rig.pump();
    assert!(ctl.state.borrow().disk_busy(), "the move runs");
    drop(decodes);
    rig.until("the balance measured", Duration::from_secs(60), || {
        rig.pump();
        panel.get_balance_fraction() >= 1.0
    });
    let was: Vec<PathBuf> = ["A.tif", "B.tif"].iter().map(|n| folder.join(n)).collect();
    let dated = folder.join(oni_library::roll_folder::dated(oni_settings::Date::now()));
    let now: Vec<PathBuf> = ["A.tif", "B.tif"].iter().map(|n| dated.join(n)).collect();
    // Twin: measured on the paths the press read, the balance lays nothing while the move holds the disk.
    for _ in 0..20 {
        rig.pump();
        assert!(was.iter().chain(&now).all(|p| !balanced(p)), "the balance waits for the move");
        assert!(panel.get_balancing(), "the key held until its balance lands");
        std::thread::sleep(Duration::from_millis(25));
    }
    drop(turn);
    *rig.writing.borrow_mut() = waits;
    rig.until("the move landed", Duration::from_secs(60), || {
        rig.pump();
        !ctl.state.borrow().disk_busy() && now.iter().all(|p| p.exists())
    });
    rig.until("the balance landed in the new roll", Duration::from_secs(60), || {
        rig.pump();
        now.iter().all(|p| balanced(p))
    });
    assert!(!panel.get_balancing(), "the key let go once its balance landed");
    for p in &was {
        assert!(!p.exists() && !balanced(p), "nothing written where {} was", p.display());
    }
    let left = std::fs::read_dir(&folder).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned());
    let ghosts: Vec<String> = left.filter(|n| n.starts_with("A.") || n.starts_with("B.")).collect();
    assert!(ghosts.is_empty(), "no sidecar left where the photos were: {ghosts:?}");
    assert!(!balanced(&folder.join("C.tif")), "C, not picked, takes no balance");
}
