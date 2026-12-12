//! The known fields against the simulated The Lens DB: the Info's body and lens drop the Kit's pieces, the names typed
//! before and the search's line; a name picked or typed is written on the roll and joins the collection.

use crate::common::{self, Root};
use serde_json::Value;

/// Signed in, a Nikon body taken into the Kit through the search's sheet.
const KIT: [&str; 11] = ["wait 2000", "kit connect", "wait 500", "kit approve", "wait 2500", "kit search 1", "kit type nikon", "wait 2500", "kit take 0", "kit done", "wait 2500"];

fn words(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|w| w.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

/// The bodies or the lenses the support folder's collection keeps.
fn kept(root: &Root, list: &str) -> Vec<String> {
    let read = std::fs::read_to_string(root.support().join("collection.json")).unwrap_or_default();
    words(&serde_json::from_str::<Value>(&read).unwrap_or_default()[list])
}

#[test]
fn the_body_drops_the_kit_and_a_name_given_joins_the_collection() {
    let root = Root::new("known-body");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "select 0",
        "wait 800",
        "state rest",
        "click known-info-body 0.3 0.5",
        "wait 400",
        "state dropped",
        "click known-info-body-card-0 0.5 0.5",
        "wait 800",
        "state picked",
        "info body Leica M6",
        "wait 800",
        "state typed",
        "click known-info-body 0.3 0.5",
        "wait 400",
        "state offered",
        "keys escape",
        "wait 400",
        "state escaped",
    ];
    common::run(&root, &[&KIT[..], &steps[..]].concat(), &[("ONI_TLDB", "fake")]);

    let rest = root.state("rest");
    assert!(rest["kit"]["known"].is_null() && words(&rest["kit"]["typed"][0]).is_empty(), "twin: no list and no name kept at first: {}", rest["kit"]);
    let kit = words(&rest["kit"]["bodies"]);
    assert!(!kit.is_empty(), "the Kit holds a body: {}", rest["kit"]);

    let dropped = &root.state("dropped")["kit"]["known"];
    assert_eq!(dropped["dropped"], "known-info-body", "a press on the field drops its list: {dropped}");
    assert_eq!((words(&dropped["cards"]), dropped["search"].clone(), dropped["none"].clone()), (kit.clone(), true.into(), false.into()), "{dropped}");

    let picked = root.state("picked");
    assert_eq!(picked["roll"]["body"], kit[0].as_str(), "the card picked is the roll's body: {}", picked["roll"]);
    assert!(picked["kit"]["known"].is_null(), "the pick closes the list: {}", picked["kit"]["known"]);

    assert!(picked["probes"].get("known-info-body-served").is_some(), "a Kit piece's name shows The Lens DB's disc in the field");
    let typed = root.state("typed");
    assert_eq!(typed["roll"]["body"], "Leica M6", "{}", typed["roll"]);
    assert!(typed["probes"].get("known-info-body-served").is_none(), "twin: a name the Kit lacks shows no disc");
    assert_eq!(kept(&root, "bodies"), ["Leica M6".to_string(), kit[0].clone()], "the last given first, kept in the support folder");

    let offered = &root.state("offered")["kit"]["known"];
    assert_eq!(words(&offered["names"]), ["Leica M6"], "a name the Kit holds shows as its card alone: {offered}");
    assert_eq!(words(&offered["cards"]), kit);

    // A run's window is never the active one, so no blur is told: the list's lines laid are what shows.
    let escaped = root.state("escaped");
    assert!(offered["cards"].as_array().is_some() && root.state("offered")["probes"].get("known-info-body-card-0").is_some(), "twin: the card laid while dropped");
    assert!(escaped["probes"].get("known-info-body-card-0").is_none() && escaped["roll"]["body"] == "Leica M6", "Escape closes the list, the body kept");
}

#[test]
fn the_lens_known_by_none_says_so_and_its_search_drops_it_again() {
    let root = Root::new("known-lens");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000",
        "select 0",
        "wait 800",
        "click known-info-lens 0.3 0.5",
        "wait 400",
        "state none",
        "click known-info-lens-search 0.5 0.5",
        "wait 600",
        "state searching",
        "kit done",
        "wait 800",
        "state back",
    ];
    common::run(&root, &steps, &[("ONI_TLDB", "fake")]);

    let none = &root.state("none")["kit"]["known"];
    assert_eq!(none["dropped"], "known-info-lens", "{none}");
    assert!(none["none"] == true && words(&none["cards"]).is_empty() && words(&none["names"]).is_empty(), "no lens known yet: {none}");
    let searching = root.state("searching");
    assert!(searching["sheets"]["kit"] == true && searching["kit"]["known"].is_null(), "the search's line opens the sheet over the list: {}", searching["sheets"]);
    let back = root.state("back");
    assert_eq!((back["sheets"]["kit"].clone(), back["kit"]["known"]["dropped"].clone()), (false.into(), "known-info-lens".into()), "the list drops again as the sheet closes");
    assert!(kept(&root, "lenses").is_empty(), "twin: a list opened and closed writes nothing");
}

#[test]
fn the_bodies_the_rolls_name_are_taken_in_once() {
    let (fresh, seeded) = (Root::new("known-seed"), Root::new("known-seed-again"));
    for (root, laid) in [(&fresh, None), (&seeded, Some(r#"{"bodies":["Leica M6"],"seeded":true}"#))] {
        let frames = common::roll(root, &["A.tif", "B.tif", "C.tif"]);
        let (nikon, pentax) = (oni_settings::Film::new("Nikon"), oni_settings::Film::new("Pentax"));
        let films = [(&nikon, "Nikon F3"), (&nikon, "Nikon F3"), (&pentax, "Pentax MX")];
        for (frame, (film, body)) in frames.iter().zip(films) {
            let mut s = common::sidecar(frame);
            s.film = Some(oni_settings::Film { camera_body: Some(body.into()), ..film.clone() });
            oni_settings::sidecar::write(&s, frame, oni_settings::sidecar::WriteOptions::default()).unwrap();
        }
        common::run(root, &["wait 500"], &[("ONI_TLDB", "fake")]);
        // A first launch may read the index before its folder fills it: the next one starts on the collection laid.
        let file = root.support().join("collection.json");
        match laid {
            Some(text) => std::fs::write(&file, text).unwrap(),
            None => drop(std::fs::remove_file(&file)),
        }
        common::run(root, &["wait 1500", "state launched"], &[("ONI_TLDB", "fake")]);
    }
    let launched = fresh.state("launched");
    assert_eq!(words(&launched["kit"]["typed"][0]), ["Nikon F3", "Pentax MX"], "the body on the most photos first: {}", launched["kit"]);
    assert_eq!(kept(&fresh, "bodies"), ["Nikon F3", "Pentax MX"], "kept in the support folder");
    let read = std::fs::read_to_string(fresh.support().join("collection.json")).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&read).unwrap()["seeded"], true, "once");
    // Twin: a collection seeded already takes nothing in again, a body forgotten staying gone.
    assert_eq!(kept(&seeded, "bodies"), ["Leica M6"]);
    assert_eq!(words(&seeded.state("launched")["kit"]["typed"][0]), ["Leica M6"]);
}

/// The open photo's export sheet, its line's camera picked from its chevron's menu.
const LINED: [&str; 9] = ["edit", "until shown 4000", "export-sheet", "wait 1500", "state opened", "context line camera", "wait 300", "context pick 0", "wait 600"];

#[test]
fn a_camera_picked_on_an_export_line_joins_the_collection_once_written() {
    let root = Root::new("known-line");
    common::roll(&root, &["A.tif"]);
    let into = format!("export {}", root.scans().join("Out").join("A.tif").display());
    let steps = ["state lined", &into, "until exported 8000", "wait 400", "state written"];
    common::run(&root, &[&KIT[..], &LINED[..], &steps[..]].concat(), &[("ONI_TLDB", "fake")]);

    let opened = root.state("opened");
    let kit = words(&opened["kit"]["bodies"]);
    let lined = root.state("lined");
    assert_eq!(lined["export"]["line"]["camera"], kit[0].as_str(), "{}", lined["export"]["line"]);
    for at in ["opened", "lined"] {
        assert!(words(&root.state(at)["kit"]["typed"][0]).is_empty(), "no body kept before the export writes ({at}): {}", root.state(at)["kit"]);
    }
    assert!(root.scans().join("Out").join("A.tif").exists(), "the export wrote its file");
    assert_eq!(words(&root.state("written")["kit"]["typed"][0]), [kit[0].clone()], "the line's camera joins as the export writes");
    assert_eq!(kept(&root, "bodies"), [kit[0].clone()], "kept in the support folder");
}

#[test]
fn a_camera_named_on_an_export_never_written_is_never_kept() {
    let root = Root::new("known-line-cancelled");
    common::roll(&root, &["A.tif"]);
    // The sheet closed unwritten, then the photo exported with no sheet: its lines are no hand's.
    let into = format!("export {}", root.scans().join("Out").join("A.tif").display());
    let steps = ["state lined", "export-sheet", "wait 600", "state cancelled", &into, "until exported 8000", "wait 400", "state written"];
    common::run(&root, &[&KIT[..], &LINED[..], &steps[..]].concat(), &[("ONI_TLDB", "fake")]);

    let kit = words(&root.state("opened")["kit"]["bodies"]);
    assert_eq!(root.state("lined")["export"]["line"]["camera"], kit[0].as_str(), "twin: the line did name the camera");
    assert_eq!(root.state("cancelled")["sheets"]["export"], false, "the sheet closed");
    assert!(root.scans().join("Out").join("A.tif").exists(), "twin: an export was written, from no sheet");
    assert!(words(&root.state("written")["kit"]["typed"][0]).is_empty(), "{}", root.state("written")["kit"]);
    assert!(kept(&root, "bodies").is_empty(), "a name from an export cancelled is never kept");
}

/// The export line's camera is a known field as the Info's body is: a press drops the Kit's pieces and the search; its
/// film stock keeps its chevron's menu.
#[test]
fn the_export_line_s_camera_drops_the_kit() {
    let root = Root::new("known-line-field");
    common::roll(&root, &["A.tif"]);
    let opened = ["edit", "until shown 4000", "export-sheet", "wait 1500", "state opened"];
    let steps = ["click known-line-0-camera 0.3 0.5", "wait 400", "state dropped"];
    common::run(&root, &[&KIT[..], &opened[..], &steps[..]].concat(), &[("ONI_TLDB", "fake")]);

    let opened = root.state("opened");
    let kit = words(&opened["kit"]["bodies"]);
    assert!(opened["kit"]["known"].is_null(), "twin: no list before the press: {}", opened["kit"]["known"]);
    let dropped = root.state("dropped");
    let known = &dropped["kit"]["known"];
    assert_eq!(known["dropped"], "known-line-0-camera", "a press on the line's camera drops its list: {known}");
    assert_eq!((words(&known["cards"]), known["search"].clone()), (kit, true.into()), "{known}");
    // Twin: the film stock is no known field, its chevron's menu kept.
    assert!(dropped["probes"].get("known-line-0-film").is_none() && dropped["probes"].get("line-0-film").is_some(), "the film stock keeps its chevron");
}
