//! The balance key on many photos: their sidecars read off the window on a slow card, the window answering, the key
//! held and shown from the press to its landing; its measures landing while another disk gesture runs wait for it.

use oni_app::{Act, Choice, Library, PanelState, Told};
use oni_settings::atomic::SLOW_DRIVE_MS;
use oni_settings::sidecar;
use slint::ComponentHandle;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use crate::common;

/// A camera's card: each sidecar's read and each flush this long.
const CARD_MS: u64 = 60;
/// The longest turn of the window's loop the press may take.
const LONGEST: Duration = Duration::from_millis(600);

pub(crate) fn the_balance_key_reads_its_photos_off_the_window_on_a_slow_card() {
    const PHOTOS: usize = 24;
    let root = common::Root::new("balance-off-window");
    let folder = root.join("Scans");
    let names: Vec<String> = (0..PHOTOS).map(|i| format!("B{i:02}.tif")).collect();
    for (i, n) in names.iter().enumerate() {
        common::graded_tiff(&folder.join(n), 96, 64, 0.2 + 0.6 * i as f32 / PHOTOS as f32);
    }
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, panel) = (shell.ctl.clone(), shell.window.global::<PanelState>());
    app.read(&folder);
    let canonical = |n: &str| PathBuf::from(oni_library::paths::canonical(&folder.join(n)));
    let balanced = |n: &str| sidecar::read(&canonical(n), false).is_ok_and(|l| l.settings.balance_filters.is_some());
    ctl.act(Act::SelectAll);
    rig.settle();

    SLOW_DRIVE_MS.store(CARD_MS, Ordering::Relaxed);
    let waits = rig.writing.borrow_mut().take();
    let (began, mut longest) = (Instant::now(), Duration::ZERO);
    let turn = Instant::now();
    press(shell);
    longest = longest.max(turn.elapsed());
    // The key held from the press while the sidecars are read, counting nothing yet.
    assert!(panel.get_balancing() && panel.get_balance_progress().is_empty(), "the key shows its press at once");
    let mut counted = false;
    while ctl.state.borrow().balancing_run() || ctl.state.borrow().disk_busy() {
        assert_eq!(panel.get_balancing(), ctl.state.borrow().balancing_run(), "the key shows the run it holds");
        counted |= !panel.get_balance_progress().is_empty();
        assert!(began.elapsed() < Duration::from_secs(120) * common::stretch(), "the balance never landed");
        let turn = Instant::now();
        rig.pump();
        longest = longest.max(turn.elapsed());
        std::thread::sleep(Duration::from_millis(5));
    }
    SLOW_DRIVE_MS.store(0, Ordering::Relaxed);
    *rig.writing.borrow_mut() = waits;
    println!("balanced in {:.0} ms, the longest turn {:.0} ms", ms(began.elapsed()), ms(longest));
    assert!(names.iter().all(|n| balanced(n)), "every photo balanced");
    assert!(counted && !panel.get_balancing(), "the key counted its measures, then let go");
    assert!(longest < LONGEST, "the window answers while the photos are read: a turn took {:.0} ms", ms(longest));

    // Twin: the same sidecars read on the interface's thread, as the press once did, hold the loop past the bound.
    SLOW_DRIVE_MS.store(CARD_MS, Ordering::Relaxed);
    let turn = Instant::now();
    let read = names.iter().filter(|n| sidecar::read(&canonical(n), false).is_ok()).count();
    let held = turn.elapsed();
    SLOW_DRIVE_MS.store(0, Ordering::Relaxed);
    assert_eq!(read, PHOTOS);
    println!("the twin held the loop {:.0} ms", ms(held));
    assert!(held >= LONGEST, "read on the interface's thread, the loop is held {:.0} ms", ms(held));
}

pub(crate) fn a_balance_measured_while_a_disk_gesture_runs_lands_after_it() {
    let root = common::Root::new("balance-after-disk");
    let folder = root.join("Scans");
    for (n, tone) in [("A.tif", 0.8), ("B.tif", 0.6), ("C.tif", 0.4), ("D.tif", 0.2)] {
        common::graded_tiff(&folder.join(n), 120, 80, tone);
    }
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let (lib, panel, told) = (w.global::<Library>(), w.global::<PanelState>(), w.global::<Told>());
    app.read(&folder);
    let canonical = |n: &str| PathBuf::from(oni_library::paths::canonical(&folder.join(n)));
    let read = |n: &str| sidecar::read(&canonical(n), false).ok();
    let balanced = |n: &str| read(n).is_some_and(|l| l.settings.balance_filters.is_some());
    let tile = |n: &str| oni_app::app::tiles(w).into_iter().find(|t| t.caption == n).unwrap().index;
    lib.invoke_tile_clicked(tile("A"), false, false);
    lib.invoke_tile_clicked(tile("C"), false, true);
    rig.settle();

    // The press measures A to C, their decodes held; meanwhile D goes to the ONI Trash, held on the disk's turn.
    let decodes = [oni_app::decode_gate::slot(), oni_app::decode_gate::slot()];
    press(shell);
    rig.until("the key counting", Duration::from_secs(30), || panel.get_balancing());
    let waits = rig.writing.borrow_mut().take();
    lib.invoke_tile_clicked(tile("D"), false, false);
    rig.pump();
    let turn = oni_app::app::disk_turn();
    ctl.act(Act::Remove);
    assert!(ctl.state.borrow().disk_busy(), "the move to the ONI Trash runs");
    drop(decodes);
    rig.until("the balance measured", Duration::from_secs(60), || {
        rig.pump();
        panel.get_balance_fraction() >= 1.0
    });
    // Twin: the measures are in while the move holds the disk, the very moment a press was once refused.
    for _ in 0..40 {
        rig.pump();
        assert!(!told.get_shown(), "no press refused: {}", told.get_message());
        assert!(!balanced("A") && ctl.state.borrow().disk_busy(), "the balance waits for the move");
        assert!(panel.get_balancing(), "the key held until its balance lands");
        std::thread::sleep(Duration::from_millis(25));
    }
    drop(turn);
    *rig.writing.borrow_mut() = waits;
    rig.until("the balance landed after the move", Duration::from_secs(60), || {
        rig.pump();
        ["A", "B", "C"].iter().all(|n| balanced(&format!("{n}.tif")))
    });
    assert!(read("D.tif").is_some_and(|l| l.trashed_at.is_some()), "the move landed too");
    assert!(!panel.get_balancing(), "the key let go once its balance landed");
}

/// The balance key pressed on a selection, Each answered: every photo balanced on its own.
fn press(shell: &oni_app::app::Shell) {
    shell.ctl.act(Act::AutoBalance);
    shell.window.global::<Choice>().invoke_chosen(0);
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}
