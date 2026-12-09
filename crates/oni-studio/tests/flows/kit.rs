//! My Kit against the simulated The Lens DB: connected through the browser's page, searched, two pieces added in
//! one change at Done, one made the default, all kept in the support folder.

use crate::common::{self, Root};

#[test]
fn the_kit_signs_in_searches_adds_and_prefers() {
    let root = Root::new("kit");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000",
        "state out",
        "kit connect",
        "wait 500",
        "state waiting",
        "kit approve",
        "wait 2500",
        "state in",
        "kit search 0",
        "kit type nikon",
        "wait 2500",
        "state found",
        "kit take 0",
        "kit take 1",
        "kit done",
        "wait 2500",
        "kit prefer body 0",
        "wait 300",
        "state done",
        "kit disconnect",
        "wait 500",
        "state gone",
    ];
    common::run(&root, &steps, &[("ONI_TLDB", "fake")]);

    let out = root.state("out");
    assert_eq!((out["kit"]["linked"].clone(), out["kit"]["waiting"].clone()), (false.into(), false.into()), "signed out at first");
    assert_eq!(root.state("waiting")["kit"]["waiting"], true, "Connect waits on the browser");
    let signed = root.state("in");
    assert_eq!(signed["kit"]["linked"], true, "the browser's approval signs ONI in");
    let before = signed["kit"]["bodies"].as_array().unwrap().len();
    let found = root.state("found");
    let names: Vec<&str> = found["kit"]["found"].as_array().unwrap().iter().filter_map(|v| v.as_str()).collect();
    assert!(names.len() >= 2 && names.iter().all(|n| n.contains("Nikon")), "the search finds Nikon's pieces: {names:?}");
    assert_eq!(found["sheets"]["kit"], true, "the search's sheet is open");
    let done = root.state("done");
    assert_eq!(done["sheets"]["kit"], false, "Done closes the sheet once the service holds the picks");
    let bodies: Vec<&str> = done["kit"]["bodies"].as_array().unwrap().iter().filter_map(|v| v.as_str()).collect();
    assert_eq!(bodies.len(), before + 2, "two bodies added: {bodies:?}");
    assert!(names[..2].iter().all(|n| bodies.contains(n)), "the two picked: {bodies:?}");

    let gone = root.state("gone");
    assert!(gone["kit"]["linked"] == false && gone["kit"]["bodies"].as_array().is_some_and(Vec::is_empty), "Disconnect signs out and drops the copy: {}", gone["kit"]);
    assert!(!root.support().join("kit.json").exists(), "the copy's file removed");
    let collection: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(root.support().join("collection.json")).unwrap()).unwrap();
    assert_eq!(collection["default_body"], bodies[0], "the first body made the default");
}
