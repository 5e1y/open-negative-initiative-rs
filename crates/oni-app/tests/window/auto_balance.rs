//! Auto White Balance in the window, on roll #8: a photo never balanced opens on Auto Warm, its reading kept in its
//! sidecar; every choice then lands within the press and shows in the next render, with no reading, Original on the
//! filters at rest and kept as the photo opens again; the next photo, read ahead, opens on Warm at once; a pick of the
//! bare film reads the open photo again. Twins: a moved input reads again; a hand on Temperature shows no choice.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::measuring::{self, READINGS};
use oni_app::{Canvas, PanelState};
use oni_core::balance::{Auto, WARMTH};
use oni_app::app::{Options, Shell};
use oni_core::{Archive, EditorStore};
use oni_settings::PipelineSettings;
use slint::platform::WindowEvent;
use slint::{ComponentHandle, PhysicalSize};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use crate::common;

/// A choice's render, from the press to the canvas, within what a slider's notch takes.
const NEXT_RENDER: Duration = Duration::from_millis(500);

/// Roll #8 as hard links beside copies of its sidecars, so no sidecar is written beside the originals; its first two
/// frames carry no balance, their filters at rest.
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
    let unbalanced = |s: &PipelineSettings| {
        let mut out = PipelineSettings { balance_filters: None, balance_mode: None, ..s.clone() };
        out.print.set_filters([0.0; 3]);
        out
    };
    for name in ["DSC_6432.NEF", "DSC_6433.NEF"] {
        oni_settings::sidecar::update(&dir.join(name), true, unbalanced).unwrap();
    }
    dir
}

pub(crate) fn a_photo_opens_on_auto_warm_and_each_choice_lands_in_the_next_render_unread() {
    let roll = oni_fixtures::folder(oni_fixtures::RAW_DIR);
    if !roll.join("DSC_6433.NEF").exists() {
        return println!("SKIPPED the balance's opening: roll #8 is absent");
    }
    if !oni_fixtures::heavy("the balance's opening") {
        return;
    }
    let gpu = match oni_app::render::Device::open() {
        Ok(gpu) => gpu,
        Err(e) => return println!("SKIPPED the balance's opening: {e}"),
    };
    let rig = common::rig();
    let window = rig.window.clone();
    let folder = mirror(&roll);
    let store = EditorStore::new(Archive::new(Vec::new(), oni_decode::decodes_via_mosaic));
    // Settings choose Warm, the choice whose warmth below tells it from the correction.
    let options = Options::default();
    let mut preferences = oni_app::preferences::Preferences::load(&options.support);
    preferences.set(oni_app::preferences::AUTO_BALANCE, serde_json::to_value(Auto::Warm).unwrap()).unwrap();
    let shell = Shell::new(store, oni_app::render::Engine::shared(&gpu), options).unwrap();
    window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: 1.0 });
    window.set_size(PhysicalSize::new(1280, 800));
    shell.window.show().unwrap();
    shell.open_folder(&folder);
    let ctl = shell.ctl.clone();
    let w = &shell.window;
    let (panel, canvas) = (w.global::<PanelState>(), w.global::<Canvas>());
    let live = || ctl.state.borrow().store().settings().clone();
    let readings = || READINGS.load(Ordering::SeqCst);
    rig.until("the library read", Duration::from_secs(120), || ctl.state.borrow().read_done());
    w.global::<oni_app::Library>().invoke_tile_opened(0);
    rig.until("the first render", Duration::from_secs(300), || ctl.state.borrow().renders() >= 1);
    let open = ctl.state.borrow().open_path().unwrap().to_string();
    assert!(open.ends_with("DSC_6432.NEF"), "{open}");

    // Nothing kept for it, the photo is read once off the interface thread and opens on Settings' choice, shown.
    rig.until("the opening's reading", Duration::from_secs(300), || live().auto_balance_mode() == Some(Auto::Warm));
    rig.pump();
    assert!(!ctl.state.borrow().store().can_undo(), "the opening's reading adds no step");
    assert_eq!(panel.get_balance_mode(), 3, "the select shows Warm");
    let warm = live();
    let filters = warm.balance_filters.unwrap();
    let kept = oni_settings::sidecar::auto_balance(Path::new(&open), true).expect("the reading written in the sidecar");
    assert_eq!((kept.fingerprint, kept.filters), (measuring::fingerprint(&open, &warm).unwrap(), filters), "kept for the photo as it reads now");
    let axes = |f: [f32; 3]| (f[0] - f[2], (f[0] + f[2]) / 2.0 - f[1]);
    let ((wt, wn), (nt, nn)) = (axes(warm.print.filters()), axes(filters));
    assert!((wt - nt - WARMTH).abs() < 1e-5 && (wn - nn).abs() < 1e-5, "Warm is the correction, warmer: {:?} {filters:?}", warm.print.filters());

    // Each choice lands within the press, unread, and the canvas shows it in its next render.
    for (i, auto) in [(1, Auto::Neutral), (2, Auto::Soft), (4, Auto::Cold), (3, Auto::Warm)] {
        let (read, rendered, started) = (readings(), ctl.state.borrow().renders(), Instant::now());
        panel.invoke_auto_balance_picked(i);
        let s = live();
        assert_eq!((s.auto_balance_mode(), s.balance_filters), (Some(auto), Some(filters)), "{auto:?} landed within the press");
        rig.until(&format!("{auto:?} rendered"), Duration::from_secs(30), || ctl.state.borrow().renders() > rendered);
        let took = started.elapsed();
        println!("{auto:?}: from the press to the next render in {took:?}");
        assert_eq!(readings(), read, "{auto:?} read the photo again");
        assert!(took < NEXT_RENDER * common::stretch(), "{auto:?} took {took:?}");
    }
    assert_eq!(live().print.filters(), warm.print.filters());

    // Twins: a hand on Temperature shows no choice, undone it is back; a gain moved is read again at the next press.
    w.global::<oni_app::Store>().invoke_step(oni_app::fields::Field::Temperature.index(), 1);
    rig.pump();
    assert_eq!(panel.get_balance_mode(), -1, "a hand on Temperature lights no choice");
    ctl.act(oni_app::Act::Undo);
    rig.pump();
    assert_eq!(panel.get_balance_mode(), 3, "undone, Warm is back");
    w.global::<oni_app::Store>().invoke_step(oni_app::fields::Field::GainRed.index(), 1);
    rig.pump();
    let read = readings();
    panel.invoke_auto_balance_picked(1);
    rig.until("the moved photo read again", Duration::from_secs(300), || live().auto_balance_mode() == Some(Auto::Neutral));
    assert_eq!(readings(), read + 1, "a moved input is read again");
    assert_ne!(live().balance_filters, Some(filters));
    for _ in 0..2 {
        ctl.act(oni_app::Act::Undo);
        rig.pump();
    }
    assert_eq!(live(), warm, "each undo takes its step back");

    // Original lays the filters at rest to the bit within the press, reading nothing. Twin: Warm's are not at rest.
    let bits = |s: &PipelineSettings| s.print.filters().map(f32::to_bits);
    assert_ne!(bits(&warm), [0; 3], "twin: Warm moves the filters");
    let read = readings();
    panel.invoke_auto_balance_picked(0);
    assert_eq!((live().auto_balance_mode(), bits(&live()), readings()), (Some(Auto::Original), [0; 3], read), "Original, at rest, unread");
    rig.pump();
    assert_eq!(panel.get_balance_mode(), 0, "the select shows Original");

    // The next photo, read ahead as a neighbour, opens on Warm within its opening.
    let next = folder.join("DSC_6433.NEF");
    let next = common::spelt(&next);
    let stored = || oni_settings::sidecar::read(Path::new(&next), true).unwrap().settings;
    rig.until("the neighbour read ahead", Duration::from_secs(300), || measuring::kept(&next, &stored()).is_some());
    let (read, rendered) = (readings(), ctl.state.borrow().renders());
    w.global::<oni_app::Library>().invoke_tile_opened(1);
    assert_eq!(ctl.state.borrow().open_path(), Some(next.as_str()));
    assert_eq!(live().auto_balance_mode(), Some(Auto::Warm), "the neighbour opened on Warm at once");
    rig.until("the neighbour's render", Duration::from_secs(300), || ctl.state.borrow().renders() > rendered);
    assert_eq!(readings(), read, "the neighbour's opening read nothing");

    // A pick of the bare film elsewhere moves the roll: the open photo is read again, its choice following it, one step.
    panel.set_tab(oni_app::PanelTab::Color);
    panel.invoke_tab_picked(oni_app::PanelTab::Color);
    rig.until("the Film Base block", Duration::from_secs(60), || panel.get_base_shown());
    panel.invoke_base_fold_toggled(false);
    rig.settle();
    common::click(&rig, w, common::the(w, Role::Button, "PICK FILM BASE").middle());
    rig.settle();
    let (before, read) = (live(), readings());
    canvas.invoke_base_picked(canvas.get_picture_x() + canvas.get_picture_width() * 0.5, canvas.get_picture_y() + canvas.get_picture_height() * 0.5);
    rig.until("the base laid", Duration::from_secs(120), || live().roll_reference != before.roll_reference);
    let picked = live();
    println!("the pick: filters {:?} -> {:?}", before.balance_filters, picked.balance_filters);
    assert_eq!((readings(), picked.auto_balance_mode()), (read + 1, Some(Auto::Warm)), "the pick read the photo again, Warm kept");
    assert_ne!(picked.balance_filters, before.balance_filters, "on its new roll, its own correction");
    ctl.act(oni_app::Act::Undo);
    rig.pump();
    assert_eq!(live(), before, "one undo takes the pick and its balance back");

    // The photo left on Original opens on it again, though Settings holds Warm.
    w.global::<oni_app::Library>().invoke_tile_opened(0);
    assert_eq!(ctl.state.borrow().open_path(), Some(open.as_str()));
    rig.until("the first photo's render", Duration::from_secs(300), || ctl.state.borrow().renders() > rendered);
    rig.settle();
    assert_eq!((live().auto_balance_mode(), bits(&live())), (Some(Auto::Original), [0; 3]), "opened again on Original");
    drop(shell);
    let _ = std::fs::remove_dir_all(folder.parent().unwrap());
}
