//! Lighting's Auto key: beside the block's reset, never under it; pressed on roll #8's first frame, its White point moved
//! by hand, it lays the frame's reading alone, read off the window, Exposure kept, and one undo takes it back.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::app::{Options, Shell};
use oni_app::fields::Field;
use oni_app::{PanelState, PanelTab, Store};
use oni_core::{Archive, EditorStore};
use oni_settings::tone::Print;
use slint::platform::WindowEvent;
use slint::{ComponentHandle, PhysicalSize};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::common;

/// Roll #8 as hard links beside copies of its sidecars, so no sidecar is written beside the originals.
fn mirror(roll: &Path) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("oni-app-lighting-{}", std::process::id())).join("Roll #8");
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
    dir
}

pub(crate) fn the_auto_key_beside_lighting_s_reset_writes_the_white_point_alone_in_one_undo_step() {
    let roll = oni_fixtures::folder(oni_fixtures::RAW_DIR);
    if !roll.join("DSC_6432.NEF").exists() {
        return println!("SKIPPED the Auto key: roll #8 is absent");
    }
    if !oni_fixtures::heavy("the Auto key") {
        return;
    }
    let gpu = match oni_app::render::Device::open() {
        Ok(gpu) => gpu,
        Err(e) => return println!("SKIPPED the Auto key: {e}"),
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
    rig.until("the library read", Duration::from_secs(120), || ctl.state.borrow().read_done());
    shell.window.global::<oni_app::Library>().invoke_tile_opened(0);
    rig.until("the first render", Duration::from_secs(300), || ctl.state.borrow().renders() >= 1);
    let w = &shell.window;
    let panel = w.global::<PanelState>();
    panel.set_tab(PanelTab::Color);
    panel.invoke_tab_picked(PanelTab::Color);
    rig.settle();

    // One key in the whole tab, on Lighting's title row; Exposure moved, the block's reset comes right after it.
    let lighting = common::the(w, Role::Text, "Lighting");
    let titled = |p: &common::Placed| (p.middle().1 - lighting.middle().1).abs() < 8.0;
    assert!(titled(&common::the(w, Role::Button, "Auto")), "on the title's row");
    // Twin: a key laid under the block, a row lower, is caught.
    let key = common::the(w, Role::Button, "Auto");
    assert!(!titled(&common::Placed { y: key.y + 40.0, ..key }));
    w.global::<Store>().invoke_step(Field::Exposure.index(), 1);
    rig.settle();
    let key = common::the(w, Role::Button, "Auto");
    let resets: Vec<common::Placed> = common::placed(w, Role::Button, "Reset").into_iter().filter(|r| titled(r)).collect();
    assert_eq!(resets.len(), 1, "Lighting's reset on the key's row: {resets:?} {key:?}");
    let gap = resets[0].x - (key.x + key.width);
    assert!((0.0..24.0).contains(&gap), "the reset right beside the key: {gap} {key:?} {resets:?}");
    rig.shot("auto-lighting-key");

    // A frame may rest on its reading, which Auto White Point lays: the hand moves it off, so the press has one to write.
    w.global::<Store>().invoke_step(Field::WhitePoint.index(), 6);
    rig.settle();
    let before = ctl.state.borrow().store().settings().clone();
    let open = ctl.state.borrow().open_path().map(str::to_string).unwrap();
    let reading = oni_app::measuring::white_point(&open, &before).expect("the frame reads a White point");
    // Twin: the hand's White point is not the reading, so the press laying none would fail below.
    assert_ne!(before.print.white_point, reading, "the hand left the White point off the frame's reading");
    common::click(&rig, w, key.middle());
    assert!(panel.get_lighting(), "the key held from its press");
    rig.until("the key's landing", Duration::from_secs(300), || !panel.get_lighting());
    let after = ctl.state.borrow().store().settings().clone();
    println!("DSC_6432: White point {:+.3} from the hand's {:+.3}", after.print.white_point, before.print.white_point);
    assert_eq!(after.print.white_point, reading, "the press lays the frame's reading");
    assert!(before.print.exposure != 0.0 && after.print.exposure == before.print.exposure, "Exposure stays where the hand left it");
    let kept = Print { white_point: before.print.white_point, ..after.print };
    assert_eq!(kept, before.print, "nothing else of Lighting moves");
    assert_eq!(oni_settings::PipelineSettings { print: before.print, ..after.clone() }, before, "nothing else of the photo moves");

    ctl.act(oni_app::Act::Undo);
    rig.pump();
    assert_eq!(*ctl.state.borrow().store().settings(), before, "one undo takes it back");
    let _ = std::fs::remove_dir_all(folder.parent().unwrap());
}
