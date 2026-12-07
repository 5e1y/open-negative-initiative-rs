//! On a card as slow as an SD card, 20 ms a sidecar written, every gesture on eight hundred photos hands the window
//! back at once and lands whole: a paste on the selection, a medal, a reset, their undo, and a gain the roll shares
//! moved on its open photo, undone; a hand on the open photo meanwhile is refused and said. Each one's hold on the window and its landing are printed, the survey's measure.

use oni_app::fields::Field;
use oni_settings::frame::RollReference;
use oni_settings::sidecar::{self, WriteOptions};
use oni_settings::{ConversionMode, Id, Medal, PipelineSettings};
use slint::ComponentHandle;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::common;

const FRAMES: usize = 800;
const SLOW_MS: u64 = 20;
/// The longest a gesture may hold the window, its writes elsewhere: far under the 2 s its sidecars take on 8 threads.
const HELD: Duration = Duration::from_millis(400);

fn exposure(path: &Path) -> f32 {
    Field::Exposure.knob().get(&sidecar::read(path, false).unwrap().settings)
}

pub(crate) fn every_gesture_on_eight_hundred_photos_hands_the_window_back_on_a_slow_card() {
    oni_settings::atomic::SLOW_DRIVE_MS.store(SLOW_MS, std::sync::atomic::Ordering::Relaxed);
    let root = common::Root::new("batch-off-window");
    let folder = root.scans();
    let roll = Id::new();
    let paths: Vec<PathBuf> = (0..FRAMES).map(|i| folder.join(format!("F{i:03}.tif"))).collect();
    std::thread::scope(|s| {
        for part in paths.chunks(FRAMES / 16) {
            s.spawn(move || {
                for path in part {
                    common::linear_tiff(path, 16, 12, 0.6);
                    let mut settings = PipelineSettings::rest(ConversionMode::Negative, false);
                    settings.roll_reference = Some(RollReference { id: roll, stops: [0.0; 3], black: [0.0; 3], white: [1.0; 3],
                        base: None, median: None, awaiting_base: false, camera_channels: false });
                    sidecar::write(&settings, path, WriteOptions::default()).unwrap();
                }
            });
        }
    });
    let last = PathBuf::from(oni_library::paths::canonical(paths.last().unwrap()));
    let rest = exposure(&last);
    // Twin: the card is as slow as it says, so the same writes on the window would hold it for seconds.
    let start = Instant::now();
    sidecar::write(&sidecar::read(&last, false).unwrap().settings, &last, WriteOptions::default()).unwrap();
    assert!(start.elapsed() >= Duration::from_millis(SLOW_MS), "twin: one sidecar takes the card's time");

    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    app.edit_first();
    w.global::<oni_app::Store>().invoke_step(Field::Exposure.index(), 5);
    rig.settle();
    let copied = oni_app::store::get(ctl.state.borrow().store(), Field::Exposure);
    ctl.act(oni_app::Act::Copy);
    w.global::<oni_app::Presets>().invoke_save_confirmed();
    ctl.act(oni_app::Act::ToggleMode);
    rig.settle();
    w.global::<oni_app::Bar>().invoke_act(oni_app::Act::SelectAll);
    rig.pump();

    // Each gesture asked as the hand asks it: its hold on the window, then its writes landed.
    let gesture = |name: &str, act: oni_app::Act, landed: &dyn Fn() -> bool| {
        let start = Instant::now();
        ctl.act(act);
        let held = start.elapsed();
        rig.until(&format!("{name} landed"), Duration::from_secs(120), || {
            rig.pump();
            landed()
        });
        println!("survey: {name} on {FRAMES} photos held the window {:.0} ms, landed in {:.1} s", held.as_secs_f64() * 1000.0, start.elapsed().as_secs_f64());
        assert!(held < HELD * common::stretch(), "{name} held the window {held:?}");
    };
    let medal = |p: &Path| sidecar::read(p, false).unwrap().label;
    gesture("Paste Settings", oni_app::Act::Paste, &|| (exposure(&last) - copied).abs() < 1e-4);
    gesture("Medal", oni_app::Act::MedalGold, &|| medal(&last) == Medal::Gold);
    gesture("Undo the medal", oni_app::Act::Undo, &|| medal(&last) == Medal::None);
    gesture("Reset", oni_app::Act::Reset, &|| (exposure(&last) - rest).abs() < 1e-4);
    gesture("Undo the reset", oni_app::Act::Undo, &|| (exposure(&last) - copied).abs() < 1e-4);

    // A hand on the open photo while a gesture's frames are rewritten is refused and said, the store's value kept.
    let shown = || oni_app::store::get(ctl.state.borrow().store(), Field::Exposure);
    ctl.act(oni_app::Act::Reset);
    let (reset, told) = (shown(), w.global::<oni_app::Told>());
    w.global::<oni_app::Store>().invoke_step(Field::Exposure.index(), 5);
    assert!(ctl.state.borrow().store().rewriting(), "the reset's frames are rewritten");
    assert_eq!(shown(), reset, "the step refused");
    assert!(told.get_shown() && told.get_message().contains("still under way"), "and said: {}", told.get_message());
    told.invoke_closed();
    rig.until("the reset landed", Duration::from_secs(120), || {
        rig.pump();
        (exposure(&last) - rest).abs() < 1e-4
    });
    gesture("Undo the reset again", oni_app::Act::Undo, &|| (exposure(&last) - copied).abs() < 1e-4);

    // A field the roll shares, its red gain, moved on its open photo, written on every other frame at its rest: the
    // window's longest hold, the step's call included, a pump no longer waiting for the writes.
    app.edit_first();
    rig.settle();
    assert!(ctl.state.borrow().store().together().is_empty(), "one photo open, not the selection together");
    let waits = rig.writing.borrow_mut().take();
    let stepped = Instant::now();
    let gain = || ctl.state.borrow().store().settings().gains;
    let unmoved = gain();
    w.global::<oni_app::Store>().invoke_step(Field::GainRed.index(), 3);
    let (start, mut longest, mut queued) = (Instant::now(), stepped.elapsed(), ctl.state.borrow().store().deferring());
    assert_ne!(gain(), unmoved, "twin: nothing rewritten, the same hand moves the open photo");
    while start.elapsed() < Duration::from_secs(3) {
        let pumped = Instant::now();
        rig.pump();
        longest = longest.max(pumped.elapsed());
        queued |= ctl.state.borrow().store().deferring();
        std::thread::sleep(Duration::from_millis(5));
    }
    println!("survey: the red gain moved on a roll of {FRAMES} photos held the window {:.0} ms at its rest", longest.as_secs_f64() * 1000.0);
    assert!(queued && longest < HELD * common::stretch(), "the roll's writes held the window {longest:?}, queued: {queued}");
    *rig.writing.borrow_mut() = waits;
    rig.until("the roll written", Duration::from_secs(120), || {
        rig.pump();
        !ctl.state.borrow().store().deferring()
    });
    let gains = |p: &Path| sidecar::read(p, false).unwrap().settings.gains;
    let open = ctl.state.borrow().store().settings().gains;
    assert_eq!(gains(&last), open, "twin: the roll's last frame takes the open photo's gains once written");
    // The roll's writes joined the edit's step: one undo takes the gain back on every frame of the roll.
    ctl.act(oni_app::Act::Undo);
    rig.until("the undo written", Duration::from_secs(120), || {
        rig.pump();
        !ctl.state.borrow().store().deferring()
    });
    assert_eq!(gains(&last), ctl.state.borrow().store().settings().gains, "one undo takes the roll's gain back");
    assert_ne!(gains(&last), open, "twin: the gain moved back");
}
