use super::*;

fn ms(v: u64) -> Duration {
    Duration::from_millis(v)
}

fn story(count: usize, t0: Instant) -> Wrapped {
    let mut w = Wrapped::default();
    w.lay(vec![Scene::default(); count], vec![Light::default(); count], t0);
    w.paused = false;
    w.rerun(t0);
    w
}

#[test]
fn the_strip_comes_in_from_below_and_is_pulled_fast_then_stopped_hard() {
    if motion::reduced() {
        return;
    }
    let t0 = Instant::now();
    let mut w = story(4, t0);
    assert_eq!((w.strip(t0), w.entered(t0)), (-1.0, 0.0), "laid one frame below, unseen");
    assert_eq!((w.strip(t0 + ADVANCE), w.entered(t0 + ENTER)), (0.0, 1.0));
    let t1 = t0 + ms(1000);
    w.pull(1, t1);
    let half = w.strip(t1 + ADVANCE / 2);
    // The pull's curve stands about seven tenths of the way at half its time; twin: an even pull would stand at half.
    assert!((0.6..0.8).contains(&half), "{half}");
    assert!((half - 0.5).abs() > 0.1, "an even pull would stand at 0.5");
    assert_eq!(w.strip(t1 + ADVANCE), 1.0);
}

#[test]
fn a_frame_tells_itself_once_the_pull_has_nearly_stopped_and_one_wound_back_past_empties_after_it_left() {
    if motion::reduced() {
        return;
    }
    let t0 = Instant::now();
    let mut w = story(4, t0);
    let t1 = t0 + ms(3000);
    w.pull(1, t1);
    let delay = ADVANCE.mul_f32(TOLD_AFTER);
    assert_eq!(w.told(1, t1 + delay / 2), 0.0, "nothing told while the film still runs");
    assert!(w.told(1, t1 + delay) < 1e-3, "told from seven tenths of the pull");
    assert!((w.told(1, t1 + delay + TELL / 2) - 0.5).abs() < 0.01, "told evenly over its time");
    assert_eq!(w.told(1, t1 + delay + TELL), 1.0);
    // Twins: a frame the film has not reached is unexposed, and one it reached stays told while beside the gate.
    assert_eq!(w.told(2, t1 + ms(5000)), 0.0);
    assert_eq!(w.told(0, t1 + ms(5000)), 1.0);
    let t2 = t1 + ms(5000);
    w.pull(0, t2);
    assert_eq!(w.told(1, t2 + ADVANCE - ms(1)), 1.0, "the frame wound back keeps its words while it leaves");
    assert_eq!(w.told(1, t2 + ADVANCE), 0.0, "and is emptied once it has left the gate");
    assert_eq!(w.told(0, t2), 1.0, "the frame back in the gate is not told again");
}

#[test]
fn every_frame_wound_back_past_is_emptied_and_one_back_before_it_was_keeps_its_telling() {
    if motion::reduced() {
        return;
    }
    let t0 = Instant::now();
    let mut w = story(5, t0);
    let mut t = t0;
    for i in 1..=3 {
        t += ms(3000);
        w.pull(i, t);
    }
    let told = t + ms(3000);
    assert_eq!(w.told(3, told), 1.0);
    // Wound back twice, then on once: the frame first wound past is unexposed below the gate, as each one past it.
    w.pull(2, told);
    w.pull(1, told + ms(100));
    let on = told + ms(1000);
    w.pull(2, on);
    assert_eq!(w.told(3, on), 0.0, "the frame below the gate, wound past first, is unexposed");
    assert_eq!(w.told(2, on + ms(100)), 0.0, "the frame pulled back in after it was emptied is told from nothing");
    assert_eq!(w.told(2, on + ms(3000)), 1.0);
    // Back within a pull of leaving, the frame never emptied keeps its words; twin: one back later is told again.
    let quick = on + ms(5000);
    w.pull(1, quick);
    w.pull(2, quick + ms(100));
    assert_eq!(w.told(2, quick + ms(150)), 1.0, "back before it was emptied, still told");
    let slow = quick + ms(3000);
    w.pull(1, slow);
    w.pull(2, slow + ADVANCE + ms(100));
    assert_eq!(w.told(2, slow + ADVANCE + ms(150)), 0.0, "back after it was emptied, told from nothing again");
}

#[test]
fn the_film_runs_through_the_reading_gate_and_stands_still_where_motion_is_reduced() {
    assert_eq!(run_along(Duration::from_secs(2), true), 0.0);
    // Twin: the same run with motion moves the holes.
    assert!(run_along(Duration::from_secs(2), false) > 0.0);
}

#[test]
fn the_hold_runs_while_nothing_holds_the_story_and_stops_on_the_last_scene() {
    let t0 = Instant::now();
    let mut w = story(3, t0);
    assert_eq!(w.held(t0 + ms(2000)), ms(2000));
    w.paused = true;
    w.rerun(t0 + ms(2000));
    assert_eq!(w.held(t0 + ms(9000)), ms(2000), "a pause banks the hold");
    w.paused = false;
    w.rerun(t0 + ms(9000));
    assert_eq!(w.held(t0 + ms(9500)), ms(2500));
    w.pull(2, t0 + ms(10_000));
    // Twin: on the last scene the film does not run by itself, so it holds nothing.
    assert!(!w.running());
    assert_eq!(w.held(t0 + ms(20_000)), Duration::ZERO);
}

#[test]
fn a_photo_landing_late_comes_out_of_its_flash_and_one_laid_with_its_scene_does_not() {
    if motion::reduced() {
        return;
    }
    let t0 = Instant::now();
    let w = story(2, t0);
    assert_eq!(w.exposure(0, true, t0), 1.0, "a photo there as its scene is laid stands exposed");
    assert_eq!(w.exposure(1, false, t0), 0.0);
    let t1 = t0 + ms(800);
    assert_eq!(w.exposure(1, true, t1), 0.0, "it lands, its flash whole");
    let half = w.exposure(1, true, t1 + EXPOSE / 2);
    // An ease-out is past halfway at half its time; twin: an even exposure would stand at half.
    assert!(half > 0.6 && half < 1.0, "{half}");
    assert_eq!(w.exposure(1, true, t1 + EXPOSE), 1.0);
}
