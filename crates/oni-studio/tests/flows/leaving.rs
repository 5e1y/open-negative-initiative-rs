//! Photos open together left for one photo: an arrow opens the photo past their ends, ⌘A the photo last shown alone,
//! else the roll's first, and a photo pressed in the column opens alone, even one of those open.

use crate::common::{self, Root};
use serde_json::{Value, json};

/// Whether the state shows photos together, and the photo open.
fn open(state: &Value) -> (Value, Value) {
    (state["together"].clone(), state["photo"].clone())
}

#[test]
fn an_arrow_leaves_photos_together_for_the_photo_past_their_ends() {
    let root = Root::new("leaving-arrows");
    common::roll(&root, &["A.tif", "B.tif", "C.tif", "D.tif"]);
    let opened = ["back", "wait 1200", "select 1 2", "edit", "until shown 6000", "wait 500"];
    let steps = [
        &["wait 2000", "select 1 2", "edit", "until shown 6000", "wait 500", "state together", "keys right", "until shown 6000", "wait 500", "state right"][..],
        &opened,
        &["keys left", "until shown 6000", "wait 500", "state left", "keys right", "until shown 6000", "wait 500", "state walked", "back", "wait 1200"],
    ]
    .concat();
    common::run(&root, &steps, &[]);

    assert_eq!(open(&root.state("together")), (true.into(), "B.tif".into()), "B and C open together\n{}", root.said());
    let right = root.state("right");
    assert_eq!(open(&right), (false.into(), "D.tif".into()), "→ opens alone the photo after the last: {}", root.said());
    assert_eq!(right["selected"], json!([3]), "and it is all that is picked");
    assert_eq!(open(&root.state("left")), (false.into(), "A.tif".into()), "← opens alone the photo before the first");
    // Twin: from one photo, → walks to the next, not past a selection's end.
    assert_eq!(open(&root.state("walked")), (false.into(), "B.tif".into()), "alone, → walks from the open photo");
}

#[test]
fn back_to_one_photo_opens_the_photo_last_shown_alone_else_the_roll_s_first() {
    let root = Root::new("leaving-one");
    common::roll(&root, &["A.tif", "B.tif", "C.tif", "D.tif"]);
    let steps = [
        "wait 2000", "select 2", "edit", "until shown 6000", "wait 500", "keys cmd-a", "wait 800", "state whole", "keys cmd-a", "until shown 6000", "wait 500",
        "state one", "keys cmd-a", "wait 800", "context library pick 3", "until shown 6000", "wait 500", "state pressed", "back", "wait 1200",
    ];
    common::run(&root, &steps, &[]);
    assert_eq!(root.state("whole")["together"], true, "⌘A shows the whole roll together\n{}", root.said());
    assert_eq!(open(&root.state("one")), (false.into(), "C.tif".into()), "⌘A again opens the photo last shown alone");
    assert_eq!(open(&root.state("pressed")), (false.into(), "C.tif".into()), "a photo open together pressed in the column opens alone");

    // Twin: no photo shown alone yet, the roll's first opens, not the photo the selection stood on.
    let first = Root::new("leaving-first");
    common::roll(&first, &["A.tif", "B.tif", "C.tif"]);
    common::run(&first, &["wait 2000", "select 1 2", "edit", "until shown 6000", "wait 500", "keys cmd-a", "until shown 6000", "wait 500", "state first", "back", "wait 1200"], &[]);
    assert_eq!(open(&first.state("first")), (false.into(), "A.tif".into()), "the roll's first opens\n{}", first.said());
}
