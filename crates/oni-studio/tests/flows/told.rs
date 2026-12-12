//! The notices a gesture leaves, each under the gesture's name with the key 2.0.5 gave it: Undo walks the very step it
//! names back, Open Roll Settings opens the blocks it names; Dismiss leaves everything as the gesture left it.

use crate::common::{self, Root};
use serde_json::Value;

/// The notice's title and key in the state `name` wrote.
fn told(root: &Root, name: &str) -> (Value, Value) {
    let s = root.state(name);
    (s["notice_title"].clone(), s["notice_key"].clone())
}

#[test]
fn a_photo_sent_to_the_oni_trash_is_told_and_its_undo_brings_it_back() {
    let pressed = |name: &str, key: &str| {
        let root = Root::new(name);
        common::roll(&root, &["A.tif", "B.tif"]);
        let key = format!("click {key} 0.5 0.5");
        common::run(&root, &["wait 2000", "select 1", "keys cmd-backspace", "wait 1200", "state trashed", &key, "wait 1200", "state after"], &[]);
        root
    };
    let root = pressed("told-trash-undo", "notice-action");
    assert_eq!(told(&root, "trashed"), ("Move to ONI Trash".into(), "Undo".into()), "{}", root.said());
    assert_eq!(root.state("trashed")["trashed"], serde_json::json!(["B.tif"]), "the photo leaves the view");
    assert_eq!(root.state("after")["trashed"], serde_json::json!([]), "its Undo brings it back\n{}", root.said());
    let root = pressed("told-trash-dismiss", "notice-dismiss");
    assert_eq!(root.state("after")["trashed"], serde_json::json!(["B.tif"]), "twin: Dismiss leaves it in the ONI Trash");
}

#[test]
fn a_crop_pasted_on_the_roll_is_told_and_its_undo_takes_it_off_every_photo() {
    let pressed = |name: &str, key: &str| {
        let root = Root::new(name);
        let frames = common::roll(&root, &["A.tif", "B.tif"]);
        let key = format!("click {key} 0.5 0.5");
        let steps = [
            "wait 2000", "edit", "until shown 4000", "tab crop", "keys cmd-shift-m", "wait 300", "click copy-crop 0.5 0.5", "wait 300",
            "click paste-crop-roll 0.5 0.5", "wait 1500", "state pasted", &key, "wait 1500", "state after",
        ];
        common::run(&root, &steps, &[]);
        (root, frames)
    };
    let (root, frames) = pressed("told-paste-undo", "notice-action");
    assert_eq!(told(&root, "pasted"), ("Paste to Roll".into(), "Undo".into()), "{}", root.said());
    assert!(!common::sidecar(&frames[1]).geometry.mirrored, "its Undo takes the paste off the roll\n{}", root.said());
    let (root, frames) = pressed("told-paste-dismiss", "notice-dismiss");
    assert!(root.state("after")["notice"].is_null(), "Dismiss sends the notice away");
    assert!(common::sidecar(&frames[1]).geometry.mirrored, "twin: Dismiss leaves the paste on the roll\n{}", root.said());
}

#[test]
fn a_folder_removed_from_the_library_is_told_and_its_undo_lists_it_again() {
    let pressed = |name: &str, key: &str| {
        let root = Root::new(name);
        common::roll(&root, &["A.tif"]);
        let key = format!("click {key} 0.5 0.5");
        common::run(&root, &["wait 2000", "context folder Scans", "context pick 5", "wait 400", "state unlisted", &key, "wait 400", "state after"], &[]);
        root
    };
    let root = pressed("told-unlist-undo", "notice-action");
    assert_eq!(told(&root, "unlisted"), ("Removed from the Library".into(), "Undo".into()), "{}", root.said());
    assert_eq!(root.state("unlisted")["library"], serde_json::json!([]), "its row leaves the column");
    assert_eq!(root.state("after")["library"], serde_json::json!(["Scans"]), "its Undo lists it again\n{}", root.said());
    let root = pressed("told-unlist-dismiss", "notice-dismiss");
    assert_eq!(root.state("after")["library"], serde_json::json!([]), "twin: Dismiss leaves it off the library");
}

#[test]
fn a_stock_its_film_type_does_not_take_is_told_and_its_key_opens_the_roll_s_blocks() {
    let prepared = |name: &str, film: &str| {
        let root = Root::new(name);
        for (i, n) in ["A.tif", "B.tif"].iter().enumerate() {
            oni_fixtures::tiff::graded_tiff(&root.scans().join(n), 96, 64, 0.9 - 0.1 * i as f32);
        }
        let prepare = format!("prepare {film}");
        let steps = [
            "wait 2000", "stock kodak-portra400", "wait 300", &prepare, "wait 600", &prepare, "until prepared 30000",
            "fold Film Type", "wait 300", "state told", "click notice-action 0.5 0.5", "wait 400", "state opened",
        ];
        common::run(&root, &steps, &[]);
        root
    };
    let root = prepared("told-fell-back", "bw");
    let said = root.state("told");
    assert_eq!(told(&root, "told"), ("Film Stock".into(), "Open Roll Settings".into()), "{said}\n{}", root.said());
    assert!(said["notice"].as_str().is_some_and(|n| n.contains("isn't a black and white film")), "it names the stock let go: {}", said["notice"]);
    assert!(said["folded"].as_array().is_some_and(|f| f.contains(&"Film Type".into())), "the block folded before the press: {}", said["folded"]);
    let opened = root.state("opened");
    assert_eq!(opened["tab"], "Roll", "its key opens the Roll tab\n{}", root.said());
    assert!(!opened["folded"].as_array().is_some_and(|f| f.contains(&"Film Type".into())), "on its Film Type block unfolded: {}", opened["folded"]);
    let root = prepared("told-kept-stock", "negative");
    assert!(root.state("told")["notice_title"] != "Film Stock", "twin: a stock its type takes is laid untold\n{}", root.said());
}

#[test]
fn a_paste_and_a_reset_on_the_photos_picked_say_the_one_whose_original_is_gone() {
    let root = Root::new("told-left-out");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    // C.tif leaves once its project is made, as a move in the Finder would take it; the project keeps it listed.
    let (flag, gone) = (root.state_file("made"), frames[2].clone());
    let mover = std::thread::spawn(move || {
        for _ in 0..400 {
            if flag.exists() {
                return std::fs::remove_file(&gone).is_ok();
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        false
    });
    let steps = [
        "wait 2000", "select 0", "edit", "until shown 4000", "set lighting.exposure 0.8", "wait 600", "copy", "back", "wait 800", "select 0 1 2",
        "project new", "wait 400", "state made", "wait 1500", "project open 0", "wait 800", "select 1 2", "paste", "wait 1000", "state pasted",
        "select 0 2", "keys cmd-shift-r", "wait 1000", "state reset",
    ];
    common::run(&root, &steps, &[]);
    assert!(mover.join().unwrap(), "C.tif moved away");

    let left = |state: &str| root.state(state)["notice"].as_str().is_some_and(|w| w.contains("One photo was left out"));
    assert_eq!(told(&root, "pasted"), ("Paste Settings".into(), Value::Null), "the paste names its gesture, no key\n{}", root.said());
    assert!(left("pasted"), "and says C left out: {}", root.state("pasted")["notice"]);
    assert_eq!(told(&root, "reset"), ("Reset Settings".into(), Value::Null), "so does the reset\n{}", root.said());
    assert!(left("reset"), "C left out again: {}", root.state("reset")["notice"]);
    let exposure = |f: &std::path::Path| common::kept(f, "lighting.exposure");
    assert!((exposure(&frames[1]) - 0.8).abs() < 1e-3, "twin: B, whose original is there, took the paste: {}", exposure(&frames[1]));
    assert_eq!(exposure(&frames[0]), 0.0, "twin: A, whose original is there, reset");
}

#[test]
fn a_photo_opened_or_a_medal_laid_while_files_move_waits_said_under_its_gesture() {
    let root = Root::new("told-moving");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000", "select 0", "slow-drive 1500", "menu Remove", "wait 100", "select 1", "edit", "wait 200", "state edit", "medal 1", "wait 200",
        "state medal", "slow-drive 0", "wait 3000", "select 1", "medal 1", "wait 300", "state landed", "edit", "until shown 4000", "state opened",
    ];
    common::run(&root, &steps, &[]);

    let busy = |state: &str| root.state(state)["notice"].as_str().is_some_and(|w| w.contains("still under way"));
    assert_eq!(told(&root, "edit"), ("Edit".into(), Value::Null), "Edit asked while the move runs waits, said under its name\n{}", root.said());
    assert!(busy("edit") && root.state("edit")["editing"] == false, "no photo opens: {}", root.state("edit")["notice"]);
    assert_eq!(told(&root, "medal").0, "Something Went Wrong", "a medal laid meanwhile is refused as 2.0.5 told it\n{}", root.said());
    assert!(busy("medal") && root.state("medal")["medals"]["B.tif"] != "Gold", "none laid: {}", root.state("medal")["medals"]);
    let landed = root.state("landed");
    let photo = landed["photo"].as_str().unwrap_or_default().to_string();
    assert_eq!(landed["medals"][&photo], "Gold", "twin: the move landed, a medal goes on\n{}", root.said());
    assert_eq!(root.state("opened")["editing"], true, "twin: and the same Edit opens the photo\n{}", root.said());
}

/// A Paste to Roll pressed while the roll's writes of the first one run is refused under its name, the first one
/// landing on its own; one pressed during a measure goes on, as Prepare moves no file.
#[test]
fn a_paste_to_roll_pressed_while_the_roll_is_written_waits_said_under_its_name() {
    let root = Root::new("told-paste-twice");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000", "edit", "until shown 4000", "set lighting.exposure 0.5", "wait 1500", "copy", "slow-drive 3000", "keys cmd-alt-v", "wait 600",
        "keys cmd-alt-v", "wait 200", "state again", "slow-drive 0", "wait 5000", "state landed",
    ];
    common::run(&root, &steps, &[]);

    let again = root.state("again");
    assert_eq!(again["notice_title"], "Paste to Roll", "{}", root.said());
    assert!(again["notice"].as_str().is_some_and(|w| w.contains("still under way")), "the second waits, said so: {}", again["notice"]);
    let exposure = |i: usize| common::kept(&frames[i], "lighting.exposure");
    assert!((exposure(2) - 0.5).abs() < 1e-6, "twin: the first paste lands on the roll, the second laying nothing\n{}", root.said());
}
