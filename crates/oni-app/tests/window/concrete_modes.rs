//! A negative on its roll that took Settings' automatic modes keeps them as values of its own: the default balance and the White point it took,
//! written in its sidecar, stay when Settings turns to Auto Cold and Auto White Point off and the photo opens again.
//! Twins: a photo never opened takes Auto Cold, and no White point at its Reset.

use oni_app::preferences::DEFAULT_BALANCE;
use oni_app::{Act, AppSettings, Library};
use oni_core::balance::Auto;
use oni_settings::sidecar::{self, WriteOptions};
use oni_settings::frame::RollReference;
use oni_settings::{ConversionMode, Id, PipelineSettings};
use slint::ComponentHandle;
use std::path::PathBuf;
use std::time::Duration;

use crate::common;

pub(crate) fn a_photo_keeps_the_modes_it_took_when_settings_change() {
    let root = common::Root::new("concrete-modes");
    let folder = root.join("Phone");
    // A negative at rest on its roll.
    let mut rest = PipelineSettings::rest(ConversionMode::Negative, false);
    rest.roll_reference = Some(RollReference { id: Id::new(), stops: [0.0; 3], black: [0.0; 3], white: [1.0; 3], base: None, median: None, awaiting_base: false, camera_channels: false });
    let rest = oni_core::parameters::imported(&rest);
    let path = |name: &str| PathBuf::from(oni_library::paths::canonical(&folder.join(name)));
    for (name, tone) in [("A.tif", 0.45), ("B.tif", 0.55)] {
        common::graded_tiff(&folder.join(name), 240, 160, tone);
        sidecar::write(&rest, &path(name), WriteOptions::default()).unwrap();
    }
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let open = || ctl.state.borrow().store().settings().clone();
    app.read(&folder);
    rig.settle();
    let indices: Vec<i32> = oni_app::app::tiles(w).iter().map(|t| t.index).collect();
    let (a, b) = (*indices.iter().min().unwrap(), *indices.iter().max().unwrap());
    let opening = |tile: i32, name: &str| {
        w.global::<Library>().invoke_tile_opened(tile);
        rig.until(&format!("{name} open"), Duration::from_secs(30), || ctl.state.borrow().open_path().is_some_and(|o| o.ends_with(name)));
    };

    // A takes Settings' defaults: their balance as it opens, its White point at its Reset.
    opening(a, "A.tif");
    let a_path = common::spelt(&path("A.tif"));
    rig.until("A on the default balance, its White point read", Duration::from_secs(60), || {
        open().auto_balance_mode() == Some(DEFAULT_BALANCE) && oni_app::measuring::white::kept(&a_path, &open()).is_some()
    });
    ctl.act(Act::Reset);
    rig.until("A's Reset laid", Duration::from_secs(30), || open().print.white_point != rest.print.white_point);
    rig.settle();
    let took = open();
    assert_eq!(took.auto_balance_mode(), Some(DEFAULT_BALANCE));

    // Settings turns to Auto Cold, Auto White Point off.
    w.global::<AppSettings>().invoke_auto_balance_picked(5);
    ctl.act(Act::AutoWhitePointAfterPrepare);
    rig.pump();
    let sheet = w.global::<AppSettings>();
    assert_eq!((sheet.get_auto_balance(), sheet.get_auto_white_point()), (5, false), "Settings on Auto Cold, Auto White Point off");

    // Twin: B, never opened, takes Auto Cold, and no White point: read all the same, its Reset lays none, the mode off.
    opening(b, "B.tif");
    rig.until("B on Cold", Duration::from_secs(60), || open().auto_balance_mode() == Some(Auto::Cold));
    rig.settle();
    let b_path = common::spelt(&path("B.tif"));
    let read = oni_app::measuring::white::read(&b_path, &oni_core::parameters::reset_blank(&open()), true).expect("B reads a White point");
    assert_ne!(read, rest.print.white_point, "a White point of B's own, which a Reset would lay");
    ctl.act(Act::Reset);
    rig.settle();
    assert_eq!((open().print.white_point, open().auto_white_point), (rest.print.white_point, None), "B takes no White point");

    // A, opened again, is as it was left: Auto Warm on its own filters, its own White point, as its sidecar holds them.
    opening(a, "A.tif");
    rig.settle();
    let again = open();
    let bits = |s: &PipelineSettings| (s.print.filters().map(f32::to_bits), s.print.white_point.to_bits(), s.balance_mode);
    assert_eq!(bits(&again), bits(&took), "A keeps what it took");
    let stored = sidecar::read(&path("A.tif"), false).unwrap().settings;
    assert_eq!(bits(&stored), bits(&took), "its sidecar holds them as values");
}
