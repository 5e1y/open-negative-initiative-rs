//! A prepared roll asked again stands on its window step, the editor shut under it, until Back or Escape leaves it for
//! where it was asked; the arrows walk its frames until Tab gives the card the keyboard; the foot stacks its commit when
//! narrow and holds no Back while the roll measures.

use crate::common::{self, Root, number};

fn roll(name: &str) -> Root {
    let root = Root::new(name);
    for (i, n) in ["A.tif", "B.tif", "C.tif"].iter().enumerate() {
        oni_fixtures::tiff::graded_tiff(&root.scans().join(n), 96, 64, 0.8 - 0.2 * i as f32);
    }
    root
}

#[test]
fn a_prepared_roll_asked_again_holds_its_window_step_shut_to_the_editor_until_left() {
    let root = roll("prepare-again");
    let steps = [
        "wait 2000",
        "prepare negative",
        "wait 600",
        "prepare negative",
        "until prepared 15000",
        "wait 500",
        "back",
        "wait 800",
        "prepare negative",
        "wait 800",
        "state again",
        "edit",
        "wait 1500",
        "state refused",
        "stroke right",
        "wait 600",
        "state walked",
        "click gallery 0.5 0.5",
        "wait 800",
        "state left",
        "edit",
        "wait 3000",
        "state edited",
        "menu PrepareRoll",
        "wait 1200",
        "state from_editor",
        "window-drag 0 30 20",
        "wait 300",
        "state dragged",
        "stroke right",
        "wait 600",
        "state pressed",
        "hit tab",
        "hit tab",
        "hit tab",
        "hit tab",
        "hit tab",
        "wait 300",
        "state carded",
        "stroke right",
        "wait 600",
        "state keyed",
        "stroke escape",
        "wait 300",
        "stroke escape",
        "wait 600",
        "state asked",
        "click ask-key-0 0.5 0.5",
        "wait 3000",
        "state back",
        "prepare negative",
        "wait 800",
        "state scripted",
    ];
    common::run(&root, &steps, &[]);

    let step = |n: &str| root.state(n)["prepare_step"].clone();
    let again = root.state("again");
    assert!(again["window_step"] == true && step("again")["asked"] == true, "the prepared roll stands on its window, its column shown: {}", step("again"));
    assert!(again["probes"]["step-2"].is_array() && again["editing"] == false, "the bar holds the roll's steps");
    let refused = root.state("refused");
    assert!(refused["editing"] == false && refused["window_step"] == true, "no editor opens under the window step");
    let (first, walked) = (step("again")["shown"].clone(), step("walked")["shown"].clone());
    assert!(first.is_string() && walked.is_string() && first != walked, "an arrow walks to another frame: {first} {walked}");
    let left = root.state("left");
    assert!(left["window_step"] == false && step("left")["asked"] == false && left["ask"].is_null(), "Back leaves an unmoved window unasked");
    assert_eq!(root.state("edited")["editing"], true, "twin: the step left, the photo opens");

    let from_editor = root.state("from_editor");
    assert!(from_editor["editing"] == false && from_editor["window_step"] == true, "Prepare the Roll… leaves the editor for the window");
    let (dragged, pressed) = (root.state("dragged"), root.state("pressed"));
    assert!(dragged["keyboard"]["held"].is_null(), "a press on the card takes no keyboard: {}", dragged["keyboard"]);
    assert_ne!(step("pressed")["shown"], step("dragged")["shown"], "after a drag an arrow still walks the frames");
    assert_eq!(pressed["prepare_window"], dragged["prepare_window"], "and leaves the window where the hand laid it");
    let carded = root.state("carded");
    assert!(carded["keyboard"]["held"] == "prepare-card-keys" && carded["keyboard"]["ringed"] == true, "Tab rings the card: {}", carded["keyboard"]);
    let keyed = root.state("keyed");
    assert_eq!(step("keyed")["shown"], step("carded")["shown"], "the card holding the keyboard, an arrow walks no frame");
    assert_ne!(keyed["prepare_window"], carded["prepare_window"], "twin: it moves the window");
    let asked = root.state("asked");
    assert!(asked["ask"].is_object() && asked["window_step"] == true, "Escape asks before dropping a window moved: {}", asked["ask"]);
    let back = root.state("back");
    assert!(back["window_step"] == false && back["editing"] == true, "Discard goes back to the editor it was asked from");
    let scripted = root.state("scripted");
    assert!(scripted["window_step"] == true && scripted["editing"] == false, "a Prepare pressed under the editor leaves it for its window");
}

/// The foot's three keys in `language`: whether the commit lies under the other two, and its width.
fn foot(name: &str, language: &str) -> (bool, f64, f64) {
    let root = roll(name);
    common::run(&root, &["wait 2000", "prepare negative", "wait 800", "state foot"], &[("ONI_LANGUAGE", language)]);
    let probes = root.state("foot")["probes"].clone();
    let at = |id: &str, i: usize| number(&probes[id][i]);
    assert!(probes["prepare-cancel"].is_array() && probes["prepare-roll"].is_array(), "the foot is laid: {probes}");
    let under = at("prepare-roll", 1) >= at("prepare-cancel", 1) + at("prepare-cancel", 3);
    (under, at("prepare-roll", 2), at("window-back", 0) + at("window-back", 2) - at("prepare-cancel", 0))
}

#[test]
fn the_window_step_s_foot_lays_its_commit_under_cancel_and_back_once_one_row_cannot_hold_the_three() {
    let (under, width, row) = foot("prepare-foot-es", "es");
    assert!(under && (width - row).abs() < 1.0, "PREPARAR ROLLO goes full width under the row: {width} against {row}");
    let (under, width, _) = foot("prepare-foot-fr", "fr");
    assert!(!under && width < 200.0, "twin: PRÉPARER fits beside Retour, at its own width: {width}");
}

/// Prepare the Roll… asked from the editor, its window step left by Back, then the film step's PREPARE ROLL: the step
/// entered from the gallery leaves for the gallery; twin: asked from the editor, it leaves for the editor.
#[test]
fn the_window_step_leaves_for_where_it_was_last_entered_from() {
    let root = roll("prepare-entered");
    let steps = [
        "wait 2000", "prepare negative", "wait 600", "prepare negative", "until prepared 15000", "wait 500", "state landed", "menu PrepareRoll",
        "wait 1200", "state asked", "click window-back 0.5 0.5", "wait 400", "click prepare-roll 0.5 0.5", "wait 1200", "state pressed",
        "click prepare-cancel 0.5 0.5", "wait 1500", "state left",
    ];
    common::run(&root, &steps, &[]);
    assert_eq!(root.state("landed")["editing"], true, "the roll lands in the editor\n{}", root.said());
    let (asked, pressed) = (root.state("asked"), root.state("pressed"));
    assert!(asked["window_step"] == true && asked["prepare_step"]["from_editor"] == true, "twin: asked from the editor: {}", asked["prepare_step"]);
    assert!(pressed["window_step"] == true && pressed["prepare_step"]["from_editor"] == false, "entered from the gallery: {}", pressed["prepare_step"]);
    let left = root.state("left");
    assert!(left["window_step"] == false && left["editing"] == false, "Cancel leaves for the gallery it was entered from");
}

/// Prepare the Roll… on a roll never prepared goes on to its window step; twin: the column's film step alone is not it.
#[test]
fn prepare_the_roll_on_a_roll_never_prepared_goes_on_to_its_window() {
    let root = roll("prepare-menu-unprepared");
    common::run(&root, &["wait 2000", "state film", "menu PrepareRoll", "wait 1500", "state asked"], &[]);
    let film = root.state("film");
    assert!(film["window_step"] == false && film["roll_waits"] == true, "the roll waits on its film step: {}", film["prepare_step"]);
    assert_eq!(root.state("asked")["window_step"], true, "the menu goes on to the window\n{}", root.said());
}

/// While the roll measures, the foot holds Stop and Measuring… alone; twin: on the window step Back stands between them.
#[test]
fn the_foot_holds_no_back_while_the_roll_measures() {
    let root = roll("prepare-foot-measuring");
    let steps = ["wait 2000", "prepare negative", "wait 800", "state window", "slow-drive 3000", "prepare negative", "wait 600", "state measuring"];
    common::run(&root, &steps.into_iter().chain(["slow-drive 0", "until prepared 30000"]).collect::<Vec<_>>(), &[]);
    let probes = |n: &str| root.state(n)["probes"].clone();
    assert!(probes("window")["window-back"].is_array(), "twin: the window step holds Back");
    let measuring = root.state("measuring");
    assert!(measuring["preparing"].is_array(), "the roll measures: {}\n{}", measuring["prepare_step"], root.said());
    assert!(probes("measuring")["window-back"].is_null() && probes("measuring")["prepare-cancel"].is_array(), "no Back while it measures");
}
