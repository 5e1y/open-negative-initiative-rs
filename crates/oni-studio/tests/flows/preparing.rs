//! A roll of negatives never prepared: its photo refused by the editor until it is, the window step shown, the roll
//! measured and written, its first photo waiting on its film base, and Skip letting it go on with its frames' blacks.

use crate::common::{self, Root, number};

#[test]
fn a_negative_roll_is_prepared_its_base_skipped_and_edited() {
    let root = Root::new("negatives");
    let frames: Vec<_> = ["A.tif", "B.tif"].iter().map(|n| root.scans().join(n)).collect();
    for (i, f) in frames.iter().enumerate() {
        oni_fixtures::tiff::graded_tiff(f, 96, 64, 0.9 - 0.1 * i as f32);
    }
    let steps = [
        "wait 2000",
        "edit",
        "wait 800",
        "state refused",
        "prepare negative",
        "wait 600",
        "state window",
        "prepare negative",
        "wait 5000",
        "state prepared",
        "edit",
        "wait 3000",
        "state awaiting",
        "pass",
        "wait 2000",
        "state skipped",
    ];
    common::run(&root, &steps, &[]);

    let refused = root.state("refused");
    assert_eq!(refused["editing"], false, "a photo of a roll never prepared opens nothing");
    assert!(refused["notice"].is_string(), "a notice says to prepare it first: {refused}");
    assert_eq!(root.state("window")["window_step"], true, "Prepare goes on to the window");
    let prepared = root.state("prepared");
    assert_eq!(prepared["window_step"], false, "the window step ends once the roll is written");
    for f in &frames {
        assert!(common::sidecar(f).roll_reference.is_some(), "{} carries its roll's reference", f.display());
    }
    let awaiting = root.state("awaiting");
    assert_eq!(awaiting["editing"], true, "the prepared photo opens");
    assert_eq!(awaiting["armed"], "film_base.pick", "the editor waits on the bare film");
    let skipped = root.state("skipped");
    assert!(skipped["armed"].is_null(), "Skip lets the roll go on: {}", skipped["armed"]);
    assert!(number(&skipped["renders"]) >= 1.0 && skipped["shown"] == true, "and the photo renders");

    // A second launch: the other photo opens on its own, the skip written on every frame.
    common::run(&root, &["wait 2000", "select 1", "edit", "wait 3000", "state again"], &[]);
    let again = root.state("again");
    assert_eq!((again["editing"].clone(), again["photo"].clone()), (true.into(), "B.tif".into()), "B opens: {again}");
    assert!(again["armed"].is_null(), "no photo of the roll asks for its base again: {}", again["armed"]);
}

#[test]
fn a_roll_reset_is_unprepared_again() {
    let root = Root::new("reset-roll");
    let frames = common::roll(&root, &["A.tif", "B.tif"]);
    common::run(&root, &["wait 2000", "select 0 1", "reset-roll", "wait 1500", "state reset", "edit", "wait 800", "state refused"], &[]);

    assert!(frames.iter().all(|f| oni_settings::sidecar::read(f, false).map_or(true, |l| l.settings.roll_reference.is_none())), "no frame keeps its reference");
    let refused = root.state("refused");
    assert!(refused["editing"] == false && refused["notice"].is_string(), "a photo of the reset roll asks for a Prepare: {refused}");
}

#[test]
fn the_film_base_picked_on_the_bare_film_is_kept_for_the_roll() {
    let root = Root::new("base-pick");
    let frames: Vec<_> = ["A.tif", "B.tif"].iter().map(|n| root.scans().join(n)).collect();
    for (k, f) in frames.iter().enumerate() {
        oni_fixtures::tiff::pixels_tiff(f, 240, 160, |x, y| {
            if x < 24 {
                return [0.85, 0.55, 0.35];
            }
            let v = 0.25 + 0.3 * (x as f32 / 240.0) + 0.1 * (y as f32 / 160.0) + 0.05 * k as f32;
            [v, 0.7 * v, 0.5 * v]
        });
    }
    let steps = [
        "wait 1500",
        "prepare negative",
        "wait 300",
        "prepare negative",
        "until prepared 30000",
        "edit",
        "until shown 20000",
        "wait 500",
        "state awaiting",
        "press 0.04 0.5",
        "wait 2000",
        "state picked",
        "back",
        "wait 600",
    ];
    common::run(&root, &steps, &[]);

    let awaiting = root.state("awaiting");
    assert_eq!(awaiting["armed"], "film_base.pick", "a prepared roll waits on its bare film: {awaiting}");
    let picked = root.state("picked");
    assert!(picked["armed"].is_null(), "the pick lets the mode go: {}", picked["armed"]);
    for f in &frames {
        let reference = common::sidecar(f).roll_reference.expect("a roll reference");
        assert!(reference.base.is_some() && !reference.awaiting_base, "{} keeps the roll's base: {:?}", f.display(), reference.base);
    }
}
