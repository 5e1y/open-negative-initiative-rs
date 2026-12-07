//! Lighting's Auto key on frames edited together: their sidecars read off the window on a slow card, and its measures
//! landing while the roll's writes hold the disk wait for them, then land, the key held until then and no press refused.

use oni_app::fields::Field;
use oni_app::{Canvas, Library, PanelState, PanelTab, Store, Told};
use oni_settings::atomic::SLOW_DRIVE_MS;
use oni_settings::frame::RollReference;
use oni_settings::sidecar::{self, WriteOptions};
use oni_settings::{ConversionMode, Id, PipelineSettings};
use slint::ComponentHandle;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use crate::common;

/// A camera's card: each sidecar's read and each flush this long.
const CARD_MS: u64 = 800;
/// The longest the press may hold the window.
const LONGEST: Duration = Duration::from_millis(600);

pub(crate) fn the_auto_key_reads_frames_together_off_the_window_and_waits_for_the_rolls_writes() {
    let root = common::Root::new("auto-lighting-off-window");
    let folder = root.scans();
    let roll = Id::new();
    for (n, tone) in [("A.tif", 0.7), ("B.tif", 0.5), ("C.tif", 0.3)] {
        let path = folder.join(n);
        common::graded_tiff(&path, 120, 80, tone);
        let mut s = PipelineSettings::rest(ConversionMode::Negative, false);
        s.roll_reference = Some(RollReference { id: roll, stops: [0.0; 3], black: [0.0; 3], white: [1.0; 3], base: None, median: None, awaiting_base: false, camera_channels: false });
        sidecar::write(&s, &path, WriteOptions::default()).unwrap();
    }
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let (panel, hand, told, lib) = (w.global::<PanelState>(), w.global::<Store>(), w.global::<Told>(), w.global::<Library>());
    app.read(&folder);
    // A and B opened together, C left on the roll beside them.
    let tile = |n: &str| oni_app::app::tiles(w).into_iter().find(|t| t.caption == n).unwrap().index;
    lib.invoke_tile_clicked(tile("A"), false, false);
    lib.invoke_tile_clicked(tile("B"), true, false);
    rig.pump();
    rig.key("\r");
    rig.until("A and B together", Duration::from_secs(60), || {
        rig.pump();
        w.global::<Canvas>().get_together()
    });
    rig.settle();
    panel.set_tab(PanelTab::Color);
    panel.invoke_tab_picked(PanelTab::Color);
    let label = || ctl.state.borrow().store().history().undo_label().map(str::to_owned);

    // The press reads B's sidecar on the key's own thread, the window answering.
    SLOW_DRIVE_MS.store(CARD_MS, Ordering::Relaxed);
    let turn = Instant::now();
    panel.invoke_auto_lighting();
    let press = turn.elapsed();
    // Meanwhile the roll's red gain moves by hand: its writes on C wait on the disk's turn.
    let disk = oni_app::app::disk_turn();
    let gain = Field::GainRed.index();
    hand.invoke_press(gain, false);
    hand.invoke_drag(gain, 40.0, 300.0, false);
    rig.until("the hand's move", Duration::from_secs(10), || {
        rig.pump();
        oni_app::store::get(ctl.state.borrow().store(), Field::GainRed) != 0.0
    });
    hand.invoke_release(gain);
    SLOW_DRIVE_MS.store(0, Ordering::Relaxed);
    println!("the press held the window {:.0} ms", press.as_secs_f64() * 1000.0);
    assert!(press < LONGEST, "B read off the window: the press held it {press:?}");
    assert!(ctl.state.borrow().store().deferring(), "the roll's writes wait for the disk");
    let waits = rig.writing.borrow_mut().take();
    // Twin: the measures come in while the roll's writes hold the disk, the very moment a press was once refused.
    let until = Instant::now() + Duration::from_millis(3 * CARD_MS) * common::stretch();
    while Instant::now() < until {
        rig.pump();
        assert!(!told.get_shown(), "no press refused: {}", told.get_message());
        assert!(panel.get_lighting(), "the key held until its White point lands");
        std::thread::sleep(Duration::from_millis(25));
    }
    drop(disk);
    *rig.writing.borrow_mut() = waits;
    rig.until("the White point landed", Duration::from_secs(60), || {
        rig.pump();
        !panel.get_lighting()
    });
    assert_eq!(label().as_deref(), Some("Auto White Point on 2 photos"), "one step on the two frames together");
    assert!(!told.get_shown(), "{}", told.get_message());
}
