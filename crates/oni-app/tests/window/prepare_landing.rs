//! A long roll prepared on a slow card: its sidecars written off the interface's thread, the window answering and the
//! status bar counting them meanwhile, then the editor on its first photo.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::{App, Library, Preparing};
use oni_settings::ConversionMode;
use oni_settings::atomic::SLOW_DRIVE_MS;
use slint::ComponentHandle;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use crate::common;

const PHOTOS: usize = 96;
/// A camera's card: each file's flush this long, eight files at once, the roll about 1.2 s to write.
const CARD_MS: u64 = 100;
/// The longest turn of the window's loop the roll's landing may take, half the roll's writes.
const LONGEST: Duration = Duration::from_millis(600);

pub(crate) fn a_long_roll_on_a_slow_card_is_written_with_the_window_answering_and_its_progress_counted() {
    let root = common::Root::new("prepare-landing");
    let (folder, twin) = (root.join("Scans"), root.join("Twin"));
    for i in 0..PHOTOS {
        let tone = 0.2 + 0.6 * i as f32 / PHOTOS as f32;
        common::graded_tiff(&folder.join(format!("P{i:03}.tif")), 48, 32, tone);
        common::graded_tiff(&twin.join(format!("T{i:03}.tif")), 48, 32, tone);
    }
    let Some(app) = common::launch(root).with(|o| o.require_roll = true).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let (lib, p) = (w.global::<Library>(), w.global::<Preparing>());
    app.read(&folder);
    let canonical = |dir: &PathBuf, n: &str| oni_library::paths::canonical(&dir.join(n));
    let digital = |n: &str| oni_settings::sidecar::read(&PathBuf::from(canonical(&folder, n)), false).ok().map(|l| l.settings.mode) == Some(ConversionMode::Digital);
    lib.invoke_tile_clicked(0, false, false);
    rig.until("the film step", Duration::from_secs(30), || {
        rig.pump();
        p.get_staged() && p.get_capture() == 0
    });
    rig.settle();
    common::click(rig, w, common::the(w, Role::Tab, "Digital").middle());
    rig.settle();

    SLOW_DRIVE_MS.store(CARD_MS, Ordering::Relaxed);
    // Each turn of the window's own loop, never waiting for the rewrite as the rig's pump does.
    let waits = rig.writing.borrow_mut().take();
    common::click(rig, w, common::the(w, Role::Button, "PREPARE ROLL").middle());
    let (began, mut longest, mut counts) = (Instant::now(), Duration::ZERO, Vec::new());
    let opened = || !w.global::<App>().get_gallery() && ctl.state.borrow().open_path().is_some_and(|o| o.ends_with("P000.tif"));
    while !opened() {
        assert!(began.elapsed() < Duration::from_secs(60) * common::stretch(), "the roll never landed");
        let turn = Instant::now();
        rig.pump();
        longest = longest.max(turn.elapsed());
        if lib.get_loading() == "Writing the roll" {
            counts.push(lib.get_loading_count().to_string());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let written = began.elapsed();
    SLOW_DRIVE_MS.store(0, Ordering::Relaxed);
    *rig.writing.borrow_mut() = waits;
    println!("landed in {:.0} ms, the longest turn {:.0} ms, counts {:?}", ms(written), ms(longest), counts.first().zip(counts.last()));
    assert!((0..PHOTOS).all(|i| digital(&format!("P{i:03}.tif"))), "every photo written digital");
    assert!(longest < LONGEST, "the window answers while the roll is written: a turn took {:.0} ms", ms(longest));
    let partial = |c: &String| c.split_once('/').is_some_and(|(d, t)| d.parse::<usize>().is_ok_and(|d| d > 0 && d < PHOTOS) && t == PHOTOS.to_string());
    assert!(counts.iter().any(partial), "the status bar counts the files written: {counts:?}");
    assert!(written > LONGEST, "the card held the writes: {:.0} ms", ms(written));

    // Twin: the same roll written on the interface's thread, as a landing once was, holds the loop past the bound.
    let paths: Vec<String> = (0..PHOTOS).map(|i| canonical(&twin, &format!("T{i:03}.tif"))).collect();
    SLOW_DRIVE_MS.store(CARD_MS, Ordering::Relaxed);
    let turn = Instant::now();
    let mut store = oni_core::EditorStore::new(oni_core::Archive::new(paths.clone(), oni_decode::decodes_via_mosaic));
    let made = store.make_digital(&paths, oni_settings::VirtualStock::NEUTRAL).expect("no frame written meanwhile");
    let held = turn.elapsed();
    SLOW_DRIVE_MS.store(0, Ordering::Relaxed);
    assert_eq!(made, PHOTOS, "the twin's roll written");
    println!("the twin held the loop {:.0} ms", ms(held));
    assert!(held >= LONGEST, "written on the interface's thread, the loop is held {:.0} ms", ms(held));
}

/// A quit while the roll is written: the close waits for the writes, the window live, and lays the roll's landing before
/// the window goes, its one step recorded and the roll counted prepared.
pub(crate) fn a_quit_while_the_roll_is_written_lays_its_landing_before_the_process_ends() {
    let root = common::Root::new("prepare-landing-quit");
    let folder = root.join("Scans");
    for i in 0..PHOTOS {
        common::graded_tiff(&folder.join(format!("Q{i:03}.tif")), 48, 32, 0.2 + 0.6 * i as f32 / PHOTOS as f32);
    }
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let (lib, p) = (w.global::<Library>(), w.global::<Preparing>());
    app.read(&folder);
    lib.invoke_tile_clicked(0, false, false);
    rig.until("the film step", Duration::from_secs(30), || {
        rig.pump();
        p.get_staged() && p.get_capture() == 0
    });
    rig.settle();
    common::click(rig, w, common::the(w, Role::Tab, "Digital").middle());
    rig.settle();
    let before = ctl.state.borrow().rolls_prepared();

    SLOW_DRIVE_MS.store(CARD_MS, Ordering::Relaxed);
    let waits = rig.writing.borrow_mut().take();
    common::click(rig, w, common::the(w, Role::Button, "PREPARE ROLL").middle());
    let began = Instant::now();
    while !ctl.state.borrow().disk_busy() {
        assert!(began.elapsed() < Duration::from_secs(30) * common::stretch(), "the roll's writes never began");
        rig.pump();
        std::thread::sleep(Duration::from_millis(5));
    }
    // Twin: the quit comes while the roll is being written, its landing still to come.
    assert_eq!(ctl.state.borrow().rolls_prepared(), before, "the roll not landed yet when the window closes");
    rig.window.dispatch_event(slint::platform::WindowEvent::CloseRequested);
    assert!(w.window().is_visible(), "the close waits for the roll's writes, the window live");
    rig.until("the close goes once the roll is written", Duration::from_secs(60), || !w.window().is_visible());
    let _ = shell.last_writes();
    SLOW_DRIVE_MS.store(0, Ordering::Relaxed);
    *rig.writing.borrow_mut() = waits;
    assert_eq!(ctl.state.borrow().rolls_prepared(), before + 1, "the roll landed before the process ends");
    let label = ctl.state.borrow().store().history().undo_label().map(str::to_owned);
    assert_eq!(label.as_deref(), Some(format!("Prepare the roll of {PHOTOS} photos").as_str()), "its one step recorded");
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}
