//! The Auto White Balance segments in the window: Neutral pressed on roll #8's first frame, read off the interface thread,
//! laid whole; Soft then lays exactly half of it, Warm moves its Temperature; each taken back by one undo.

use oni_app::PanelState;
use oni_core::balance::Auto;
use oni_app::app::{Options, Shell};
use oni_core::{Archive, EditorStore};
use slint::platform::WindowEvent;
use slint::{ComponentHandle, PhysicalSize};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::common;

/// Roll #8 as hard links beside copies of its sidecars, so no sidecar is written beside the originals;
/// the first frame carries no balance.
fn mirror(roll: &Path) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("oni-app-balance-{}", std::process::id())).join("Roll #8");
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    std::fs::create_dir_all(&dir).unwrap();
    for entry in std::fs::read_dir(roll).unwrap() {
        let from = entry.unwrap().path();
        let to = dir.join(from.file_name().unwrap());
        if from.extension().is_some_and(|e| e == "json") {
            std::fs::copy(&from, &to).unwrap();
        } else {
            std::fs::hard_link(&from, &to).unwrap();
        }
    }
    let unbalanced = |s: &oni_settings::PipelineSettings| oni_settings::PipelineSettings { balance_filters: None, ..s.clone() };
    oni_settings::sidecar::update(&dir.join("DSC_6432.NEF"), true, unbalanced).unwrap();
    dir
}

pub(crate) fn the_key_balances_the_open_frame_off_the_interface_thread_and_one_undo_takes_it_back() {
    let roll = oni_fixtures::folder(oni_fixtures::RAW_DIR);
    if !roll.join("DSC_6432.NEF").exists() {
        return println!("SKIPPED the key: roll #8 is absent");
    }
    if !oni_fixtures::heavy("the Auto White Balance key") {
        return;
    }
    let gpu = match oni_app::render::Device::open() {
        Ok(gpu) => gpu,
        Err(e) => return println!("SKIPPED the key: {e}"),
    };
    let rig = common::rig();
    let window = rig.window.clone();
    let folder = mirror(&roll);
    let store = EditorStore::new(Archive::new(Vec::new(), oni_decode::decodes_via_mosaic));
    let shell = Shell::new(store, oni_app::render::Engine::shared(&gpu), Options::default()).unwrap();
    window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: 1.0 });
    window.set_size(PhysicalSize::new(1280, 800));
    shell.window.show().unwrap();
    shell.open_folder(&folder);
    let ctl = shell.ctl.clone();
    // A folder opens on the gallery; opening its first tile puts the frame in the editor.
    rig.until("the library read", Duration::from_secs(120), || ctl.state.borrow().read_done());
    shell.window.global::<oni_app::Library>().invoke_tile_opened(0);
    rig.until("the first render", Duration::from_secs(300), || ctl.state.borrow().renders() >= 1);
    let open = ctl.state.borrow().open_path().unwrap().to_string();
    assert!(open.ends_with("DSC_6432.NEF"), "{open}");
    let before = ctl.state.borrow().store().settings().clone();
    // Twin: the frame carries no press before the key, so a landing below is the key's own.
    assert!(before.balance_filters.is_none());

    let panel = shell.window.global::<PanelState>();
    panel.invoke_auto_balance_picked(0);
    rig.until("the press", Duration::from_secs(300), || ctl.state.borrow().store().settings().balance_filters.is_some());
    let after = ctl.state.borrow().store().settings().clone();
    let filters = after.balance_filters.unwrap();
    println!("DSC_6432 balanced to {filters:?}");
    assert!((filters[0] + filters[1] + filters[2]).abs() < 1e-5, "the filters carry no common part");
    let laid = after.print.filters();
    assert_eq!((after.auto_balance_mode(), laid), (Some(Auto::Neutral), filters), "Neutral lays the whole correction");
    assert_eq!(after.roll_reference, before.roll_reference, "a frame on its roll keeps its reference");

    panel.invoke_auto_balance_picked(1);
    rig.until("Soft", Duration::from_secs(300), || ctl.state.borrow().store().settings().auto_balance_mode() == Some(Auto::Soft));
    let soft = ctl.state.borrow().store().settings().clone();
    assert_eq!(soft.balance_filters, Some(filters), "one correction, two shares");
    assert_eq!(soft.print.filters(), filters.map(|f| f * 0.5), "Soft lays exactly half of Neutral");
    // Twin: Neutral's own landing is not the half.
    assert_ne!(soft.print.filters(), laid);

    panel.invoke_auto_balance_picked(2);
    rig.until("Warm", Duration::from_secs(300), || ctl.state.borrow().store().settings().auto_balance_mode() == Some(Auto::Warm));
    let warm = ctl.state.borrow().store().settings().print.filters();
    let axes = |f: [f32; 3]| (f[0] - f[2], (f[0] + f[2]) / 2.0 - f[1]);
    let ((wt, wn), (nt, nn)) = (axes(warm), axes(laid));
    assert!((wt - nt - oni_core::balance::WARMTH).abs() < 1e-5 && (wn - nn).abs() < 1e-5, "Warm is Neutral, warmer: {warm:?} {laid:?}");
    rig.pump();
    assert_eq!(panel.get_balance_mode(), 2, "the segments light Warm");
    shell.window.global::<oni_app::Store>().invoke_step(oni_app::fields::Field::Temperature.index(), 1);
    rig.pump();
    assert_eq!(panel.get_balance_mode(), -1, "a hand on Temperature lights no segment");
    ctl.act(oni_app::Act::Undo);
    rig.pump();
    assert_eq!(panel.get_balance_mode(), 2, "twin: undone, Warm is back");

    for step in ["Warm", "Soft"] {
        ctl.act(oni_app::Act::Undo);
        rig.pump();
        println!("undid {step}");
    }
    assert_eq!(*ctl.state.borrow().store().settings(), after, "each undo takes its choice back whole");
    ctl.act(oni_app::Act::Undo);
    rig.pump();
    assert_eq!(*ctl.state.borrow().store().settings(), before, "one undo takes the press back whole");
    let _ = std::fs::remove_dir_all(folder.parent().unwrap());
}
