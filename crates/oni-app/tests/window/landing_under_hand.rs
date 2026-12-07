//! A balance landing under a hand down on the roll's gains: it waits for the roll's writes the hand's step leaves,
//! then lands, never dropped, the hand keeping its hold to its release.

use oni_app::fields::Field;
use oni_app::{Act, PanelState, PanelTab, Store};
use oni_settings::frame::RollReference;
use oni_settings::atomic::SLOW_DRIVE_MS;
use oni_settings::sidecar::{self, WriteOptions};
use oni_settings::{ConversionMode, Id, PipelineSettings};
use slint::ComponentHandle;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::Duration;

use crate::common;

pub(crate) fn a_balance_landing_under_a_hand_on_the_rolls_gains_waits_for_its_writes_then_lands() {
    let root = common::Root::new("landing-under-hand");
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
    let (panel, hand) = (w.global::<PanelState>(), w.global::<Store>());
    app.edit_first();
    let gain = Field::GainRed.index();
    let open_red = || oni_app::store::get(ctl.state.borrow().store(), Field::GainRed);
    let red_of = |n: &str| Field::GainRed.knob().get(&sidecar::read(&PathBuf::from(oni_library::paths::canonical(&folder.join(n))), false).unwrap().settings);
    let label = || ctl.state.borrow().store().history().undo_label().map(str::to_owned);
    let written = || {
        rig.until("the roll's writes", Duration::from_secs(60), || {
            rig.pump();
            !ctl.state.borrow().store().deferring()
        })
    };
    // A first move of the gains, so the balance kept for A no longer stands and the press measures it.
    panel.set_tab(PanelTab::Color);
    panel.invoke_tab_picked(PanelTab::Color);
    hand.invoke_press(gain, false);
    hand.invoke_drag(gain, 40.0, 300.0, false);
    hand.invoke_release(gain);
    written();
    let first = open_red();

    // Past a double click's reach, which would lay the gains back on their rest.
    std::thread::sleep(oni_app::system::double_click() + Duration::from_millis(50));
    // The press reads A's kept balance on a card this slow; meanwhile a hand comes down on the gains and stays.
    SLOW_DRIVE_MS.store(2000, Ordering::Relaxed);
    ctl.act(Act::AutoBalance);
    hand.invoke_press(gain, false);
    hand.invoke_drag(gain, 80.0, 300.0, false);
    // A drag reaches the store on the hand's own pace.
    rig.until("the hand's move", Duration::from_secs(10), || {
        rig.pump();
        open_red() != first
    });
    SLOW_DRIVE_MS.store(0, Ordering::Relaxed);
    assert!(panel.get_balancing() && label().as_deref() != Some("Balance 1 photo"), "the hand came down before the landing");
    rig.until("the balance landed", Duration::from_secs(60), || {
        rig.pump();
        !panel.get_balancing()
    });
    written();
    assert_eq!(label().as_deref(), Some("Balance 1 photo"), "the balance landed after the hand's step, never dropped");
    assert_eq!(red_of("B.tif"), open_red(), "the roll's others took the hand's step first");

    // Twin: the hand still down, its next move waits for its release, which records it.
    let landed = open_red();
    hand.invoke_drag(gain, 120.0, 300.0, false);
    rig.until("the hand's next move", Duration::from_secs(10), || {
        rig.pump();
        open_red() != landed
    });
    assert_eq!(label().as_deref(), Some("Balance 1 photo"), "no step taken under the hand");
    assert_ne!(red_of("B.tif"), open_red(), "the roll waits for the release");
    hand.invoke_release(gain);
    written();
    assert_ne!(label().as_deref(), Some("Balance 1 photo"), "the release records the hand's step");
    assert_eq!(red_of("B.tif"), open_red(), "and the roll's others take it");
}
