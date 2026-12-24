//! Prepare the Roll's own steps: a roll measured on its own frames, the screens fed as each lands, its frames written off
//! the interface thread; the window step left by Escape, asked first only when it holds a window drawn.

use crate::common::{self, Root};

#[test]
fn a_roll_measures_its_own_frames_written_off_the_interface_thread_and_leaves_another_roll_s_as_they_were() {
    let root = Root::new("prepare-own");
    let theirs = common::roll(&root, &["A.tif", "B.tif"]);
    let before: Vec<_> = theirs.iter().map(|f| common::sidecar(f).roll_reference.map(|r| r.id)).collect();
    let mine: Vec<_> = ["C.tif", "D.tif"].iter().map(|n| root.scans().join(n)).collect();
    for (i, f) in mine.iter().enumerate() {
        oni_fixtures::tiff::graded_tiff(f, 96, 64, 0.9 - 0.1 * i as f32);
    }
    let steps = ["wait 2000", "select 2", "wait 300", "state film", "slow-drive 500", "prepare negative", "wait 600", "prepare negative"];
    let steps: Vec<&str> = steps.into_iter().chain(["until landing 30000", "state landing", "until prepared 30000", "slow-drive 0", "state prepared"]).collect();
    common::run(&root, &steps, &[]);

    assert_eq!(root.state("film")["prepare"]["left_out"], 2, "the film step says the frames of another roll are left out\n{}", root.said());
    let landing = root.state("landing");
    assert_eq!(landing["prepare"]["writing"], true, "the roll's frames are written while the window still answers");
    let floor = &landing["prepare"]["floor"];
    assert!(floor["negatives"].as_u64().unwrap_or(0) >= 1 && floor["name"].as_str().is_some_and(|n| n.ends_with(".tif")), "the screens show the frames read: {floor}");
    assert_eq!(floor["voted"], 2, "the roll's screen sums the two frames measured");
    let after: Vec<_> = theirs.iter().map(|f| common::sidecar(f).roll_reference.map(|r| r.id)).collect();
    assert_eq!(after, before, "the other roll's frames keep their own reference");
    let measured: Vec<_> = mine.iter().map(|f| common::sidecar(f).roll_reference.map(|r| r.id)).collect();
    assert!(measured[0].is_some() && measured[0] == measured[1], "the roll's own frames share one reference: {measured:?}");
    assert_ne!(measured[0], before[0], "twin: the roll measured is a roll of its own, not the other one");
    assert_eq!(root.state("prepared")["prepare"]["writing"], false, "the writing over, the roll opens");
}

#[test]
fn escape_leaves_the_window_step_asking_first_only_for_a_window_drawn() {
    let root = Root::new("prepare-escape");
    for (i, n) in ["A.tif", "B.tif"].iter().enumerate() {
        oni_fixtures::tiff::graded_tiff(&root.scans().join(n), 96, 64, 0.9 - 0.1 * i as f32);
    }
    let untouched = ["wait 2000", "prepare negative", "wait 600", "keys escape", "wait 300", "state untouched"];
    let drawn = ["prepare negative", "wait 600", "window-drag 1 30 20", "wait 300", "keys escape", "wait 300", "state asked"];
    let steps: Vec<&str> = untouched.into_iter().chain(drawn).chain(["click ask-key-0 0.5 0.5", "wait 300", "state discarded"]).collect();
    common::run(&root, &steps, &[]);

    let untouched = root.state("untouched");
    assert!(untouched["window_step"] == false && untouched["ask"].is_null(), "a window never moved is left at once: {untouched}");
    let asked = root.state("asked");
    assert_eq!(asked["ask"]["title"], "Discard This Roll's Preparation?", "twin: a window drawn is asked about first");
    assert_eq!(asked["window_step"], true, "and stays while asked");
    assert_eq!(root.state("discarded")["window_step"], false, "Discard leaves the window step");
    assert!(oni_settings::prepare::read(&root.scans()).is_empty(), "and drops the roll's draft");
}

/// A measure ending while another gesture's rewrite runs on the disk lands once that rewrite has, never thrown away.
#[test]
fn a_measure_ending_under_another_gestures_writes_lands_once_they_have() {
    let root = Root::new("prepare-after-disk");
    let theirs = common::roll(&root, &["A.tif", "B.tif"]);
    let mine: Vec<_> = ["C.tif", "D.tif"].iter().map(|n| root.scans().join(n)).collect();
    for (i, f) in mine.iter().enumerate() {
        oni_fixtures::tiff::graded_tiff(f, 96, 64, 0.9 - 0.1 * i as f32);
    }
    // The measure's first reads held 3 s, the paste's reads and writes 8 s each: the measure ends while the paste writes,
    // the edit's own write landed before the drive slows.
    let steps = [
        "wait 2000", "select 2", "prepare negative", "wait 800", "slow-drive 3000", "prepare negative", "wait 100", "slow-drive 0", "select 0", "edit",
        "until shown 8000", "set lighting.exposure 0.5", "until saved 5000", "copy", "slow-drive 8000", "keys cmd-alt-v", "wait 11000", "state during",
        "slow-drive 0", "until prepared 40000", "wait 1000", "state after",
    ];
    common::run(&root, &steps, &[]);

    let during = root.state("during");
    let opened = (during["editing"].as_bool(), during["photo"].as_str());
    assert_eq!(opened, (Some(true), Some("A.tif")), "the photo picked opens, not the one Prepare's window holds: {}", root.said());
    assert!(!during["preparing"].is_null(), "the measure waits for the paste's writes: {}\n{}", during["preparing"], root.said());
    let measured: Vec<_> = mine.iter().map(|f| common::sidecar(f).roll_reference.map(|r| r.id)).collect();
    assert!(measured[0].is_some() && measured[0] == measured[1], "the roll measured lands once the disk is free: {measured:?}\n{}", root.said());
    // Twin: the paste landed too, on the other roll's frame.
    assert!((common::kept(&theirs[1], "lighting.exposure") - 0.5).abs() < 1e-6, "{}", root.said());
}
