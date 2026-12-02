//! Ten Auto White Balance choices pressed in a row on roll #8, as a hand clicking fast: each press is an edit of the open
//! photo, held under a frame, on the canvas within a render, reading nothing and laying no gallery again, the memory
//! where it was. Twin: a press that writes another photo's sidecar lays the gallery again. A frame asked of twice at
//! once is read once; a render drawn while the interface waits is laid by the next frame's start.

use oni_app::PanelState;
use oni_app::app::{ARCHIVES_LAID, Options, Shell};
use oni_app::measuring::{self, READINGS};
use oni_app::preferences::DEFAULT_BALANCE;
use oni_core::balance::Auto;
use oni_core::{Archive, EditorStore};
use oni_settings::PipelineSettings;
use slint::platform::WindowEvent;
use slint::{ComponentHandle, PhysicalSize};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use crate::common;

/// A press's work on the interface thread: one frame at 60 Hz.
const FRAME: Duration = Duration::from_micros(16_667);
/// From a press to its picture on the canvas.
const ON_CANVAS: Duration = Duration::from_millis(250);
/// What ten presses and their rest may add to the process's memory.
const GROWTH_MB: u64 = 64;

/// Roll #8's first five frames copied beside their sidecars, never balanced.
fn copied(roll: &Path, check: &str) -> PathBuf {
    let dir = oni_fixtures::scratch(check).join("Roll #8");
    std::fs::create_dir_all(&dir).unwrap();
    for n in 6432..6437 {
        let name = format!("DSC_{n}.NEF");
        std::fs::copy(roll.join(&name), dir.join(&name)).unwrap();
        let _ = std::fs::copy(roll.join(format!("{name}.json")), dir.join(format!("{name}.json")));
        let unbalanced = |s: &PipelineSettings| {
            let mut out = PipelineSettings { balance_filters: None, balance_mode: None, ..s.clone() };
            out.print.set_filters([0.0; 3]);
            out
        };
        oni_settings::sidecar::update(&dir.join(&name), true, unbalanced).unwrap();
    }
    dir
}

/// The process's resident memory, in MB.
fn resident() -> u64 {
    let out = std::process::Command::new("ps").args(["-o", "rss=", "-p", &std::process::id().to_string()]).output().unwrap();
    String::from_utf8_lossy(&out.stdout).trim().parse::<u64>().unwrap_or(0) / 1024
}

fn roll(check: &str) -> Option<PathBuf> {
    let roll = oni_fixtures::folder(oni_fixtures::RAW_DIR);
    if !roll.join("DSC_6436.NEF").exists() {
        println!("SKIPPED {check}: roll #8 is absent");
        return None;
    }
    oni_fixtures::heavy(check).then_some(roll)
}

pub(crate) fn ten_choices_in_a_row_hold_the_interface_thread_no_longer_than_a_frame() {
    let check = "the balance's spam";
    let Some(roll) = roll(check) else { return };
    let gpu = match oni_app::render::Device::open() {
        Ok(gpu) => gpu,
        Err(e) => return println!("SKIPPED {check}: {e}"),
    };
    let folder = copied(&roll, "balance-spam");
    let rig = common::rig();
    let store = EditorStore::new(Archive::new(Vec::new(), oni_decode::decodes_via_mosaic));
    let shell = Shell::new(store, oni_app::render::Engine::shared(&gpu), Options::default()).unwrap();
    rig.window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: 1.0 });
    rig.window.set_size(PhysicalSize::new(1600, 1000));
    shell.window.show().unwrap();
    shell.open_folder(&folder);
    let ctl = shell.ctl.clone();
    let w = &shell.window;
    let (panel, lib) = (w.global::<PanelState>(), w.global::<oni_app::Library>());
    let live = || ctl.state.borrow().store().settings().clone();
    rig.until("the library read", Duration::from_secs(120), || ctl.state.borrow().read_done());
    lib.invoke_tile_opened(0);
    rig.until("the opening's balance", Duration::from_secs(300), || live().auto_balance_mode() == Some(DEFAULT_BALANCE));
    let stored = |p: &Path| oni_settings::sidecar::read(p, true).unwrap().settings;
    let neighbours: Vec<PathBuf> = (6433..6435).map(|n| folder.join(format!("DSC_{n}.NEF"))).collect();
    rig.until("the neighbours read ahead", Duration::from_secs(300), || neighbours.iter().all(|p| measuring::kept(&common::spelt(p), &stored(p)).is_some()));
    rig.settle();

    let (laid, read, before) = (ARCHIVES_LAID.load(Ordering::Relaxed), READINGS.load(Ordering::SeqCst), resident());
    let (mut worst_press, mut worst_canvas) = (Duration::ZERO, Duration::ZERO);
    for i in [1, 2, 4, 3, 0, 1, 2, 4, 3, 0] {
        let (rendered, pressed) = (ctl.state.borrow().renders(), Instant::now());
        panel.invoke_auto_balance_picked(i);
        worst_press = worst_press.max(pressed.elapsed());
        assert_eq!(live().auto_balance_mode(), Some(Auto::ALL[i as usize]), "landed within the press");
        let mut on_canvas = None;
        while pressed.elapsed() < Duration::from_millis(300) {
            rig.pump();
            if on_canvas.is_none() && ctl.state.borrow().renders() > rendered {
                on_canvas = Some(pressed.elapsed());
            }
            std::thread::sleep(Duration::from_millis(4));
        }
        worst_canvas = worst_canvas.max(on_canvas.unwrap_or(Duration::MAX));
    }
    rig.settle();
    let after = resident();
    println!("ten presses: the worst held the interface thread {worst_press:?}, the worst reached the canvas after {worst_canvas:?}; memory {before} -> {after} MB");
    assert!(worst_press < FRAME * common::stretch(), "a press held the interface thread {worst_press:?}");
    assert!(worst_canvas < ON_CANVAS * common::stretch(), "a press reached the canvas after {worst_canvas:?}");
    assert_eq!(READINGS.load(Ordering::SeqCst), read, "a press read the photo");
    assert_eq!(ARCHIVES_LAID.load(Ordering::Relaxed), laid, "a press on the open photo laid the gallery again");
    assert!(after < before + GROWTH_MB, "the memory grew from {before} to {after} MB");

    // Twin: a press reaching a photo beside the open one writes its sidecar, and the gallery is laid again for it.
    lib.invoke_tile_clicked(0, false, false);
    lib.invoke_tile_clicked(1, true, false);
    rig.pump();
    panel.invoke_auto_balance_picked(0);
    rig.pump();
    assert!(ARCHIVES_LAID.load(Ordering::Relaxed) > laid, "twin: another photo's sidecar written lays its row again");
    assert_eq!(stored(&neighbours[0]).auto_balance_mode(), Some(Auto::Original));
    drop(shell);
    let _ = std::fs::remove_dir_all(folder.parent().unwrap());
}

/// A press made while the read-ahead reads the same frame waits for that reading rather than reading again. Twin: two
/// frames asked at once are two readings.
pub(crate) fn a_frame_asked_of_twice_at_once_is_read_once() {
    let check = "the balance read once";
    let Some(roll) = roll(check) else { return };
    let folder = copied(&roll, "balance-once");
    let (path, other) = (common::spelt(&folder.join("DSC_6432.NEF")), common::spelt(&folder.join("DSC_6433.NEF")));
    let s = oni_settings::sidecar::read(Path::new(&path), true).unwrap().settings;
    measuring::set_folders(&folder, None);
    if measuring::measurer().is_none() {
        return println!("SKIPPED {check}: no GPU");
    }
    let twice = |a: (String, PipelineSettings), b: (String, PipelineSettings)| {
        let read = READINGS.load(Ordering::SeqCst);
        let first = std::thread::spawn(move || measuring::measured(&a.0, &a.1));
        let second = std::thread::spawn(move || measuring::measured(&b.0, &b.1));
        let (x, y) = (first.join().unwrap(), second.join().unwrap());
        assert!(x.is_some() && y.is_some(), "both read");
        (READINGS.load(Ordering::SeqCst) - read, x, y)
    };
    let (readings, x, y) = twice((path.clone(), s.clone()), (path.clone(), s.clone()));
    assert_eq!(readings, 1, "two askers of one frame, one reading");
    assert_eq!(x.map(|o| o.filters), y.map(|o| o.filters));
    let third = common::spelt(&folder.join("DSC_6434.NEF"));
    let settings = |p: &str| oni_settings::sidecar::read(Path::new(p), true).unwrap().settings;
    let (readings, _, _) = twice((other.clone(), settings(&other)), (third.clone(), settings(&third)));
    assert_eq!(readings, 2, "twin: two frames, two readings");
    let _ = std::fs::remove_dir_all(folder.parent().unwrap());
}

/// A render drawn while the interface thread is held, as by a frame waiting for its drawable, is laid by the next
/// frame's start, its event not yet run, and laid once. Twin: with no frame begun, it waits.
pub(crate) fn a_render_drawn_while_the_interface_waits_is_laid_by_the_next_frame() {
    let check = "the render at the frame's start";
    let Some(roll) = roll(check) else { return };
    let gpu = match oni_app::render::Device::open() {
        Ok(gpu) => gpu,
        Err(e) => return println!("SKIPPED {check}: {e}"),
    };
    let folder = copied(&roll, "balance-frame");
    let rig = common::rig();
    let store = EditorStore::new(Archive::new(Vec::new(), oni_decode::decodes_via_mosaic));
    let shell = Shell::new(store, oni_app::render::Engine::shared(&gpu), Options::default()).unwrap();
    rig.window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: 1.0 });
    rig.window.set_size(PhysicalSize::new(1600, 1000));
    shell.window.show().unwrap();
    shell.open_folder(&folder);
    let ctl = shell.ctl.clone();
    let (panel, lib) = (shell.window.global::<PanelState>(), shell.window.global::<oni_app::Library>());
    let live = || ctl.state.borrow().store().settings().clone();
    rig.until("the library read", Duration::from_secs(120), || ctl.state.borrow().read_done());
    lib.invoke_tile_opened(0);
    rig.until("the opening's balance", Duration::from_secs(300), || live().auto_balance_mode() == Some(DEFAULT_BALANCE));
    rig.settle();
    let rendered = ctl.state.borrow().renders();
    panel.invoke_auto_balance_picked(0);
    // The interface thread runs nothing: the render thread draws and keeps the render for it.
    let held = Instant::now();
    while oni_app::app::renders_waiting() == 0 {
        assert!(held.elapsed() < Duration::from_secs(30) * common::stretch(), "the render was never drawn");
        std::thread::sleep(Duration::from_millis(2));
    }
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(ctl.state.borrow().renders(), rendered, "twin: with no frame begun, the render waits");
    oni_app::app::before_frame();
    assert_eq!(ctl.state.borrow().renders(), rendered + 1, "the frame's start laid the render");
    assert_eq!(ctl.state.borrow().rendered(), ctl.state.borrow().store().revision(), "the canvas shows the press");
    rig.pump();
    assert_eq!(ctl.state.borrow().renders(), rendered + 1, "its event, run after, lays nothing again");
    drop(shell);
    let _ = std::fs::remove_dir_all(folder.parent().unwrap());
}

