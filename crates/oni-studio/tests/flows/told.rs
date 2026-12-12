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
