//! The gallery's chrome as 2.0.5 laid it: ⌘ taking a tile in, ⌃ not on a Mac, a filter's photos exported with none picked,
//! the photo opened last shown again, the ONI Trash's menus and keys, the projects' medal filter and card stack, an
//! original out of reach greyed, and the report's switch wrapping inside its sheet.

use crate::common::{self, Root, number};
use serde_json::{Value, json};

fn lines(state: &Value) -> Vec<(String, Option<String>, bool)> {
    let line = |l: &Value| (l["words"].as_str().unwrap_or_default().to_string(), l["glyph"].as_str().map(str::to_string), l["rule"] == true);
    state["popup_lines"].as_array().map(|a| a.iter().map(line).collect()).unwrap_or_default()
}

fn lived(state: &Value) -> Vec<(String, bool)> {
    let pair = |p: &Value| (p[0].as_str().unwrap_or_default().to_string(), p[1] == true);
    state["live"].as_array().map(|a| a.iter().map(pair).collect()).unwrap_or_default()
}

fn menu_item(state: &Value, menu: &str, starts: &str) -> Option<String> {
    let items = state["menus"].as_array()?.iter().find(|m| m["name"] == menu)?["items"].as_array()?;
    items.iter().filter_map(|i| i["name"].as_str()).find(|n| n.starts_with(starts)).map(str::to_string)
}

/// On a Mac ⌘ takes a tile in and out; ⌃ picks nothing, a ⌃-click reaching the tile as a right click, its menu.
#[test]
fn command_takes_a_tile_in_and_out_and_control_picks_nothing_on_a_mac() {
    let root = Root::new("chrome-ctrl");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2500", "click tile-0 0.5 0.5", "wait 300", "click tile-2 0.5 0.5 1 cmd", "wait 300", "state both", "click tile-2 0.5 0.5 1 cmd", "wait 300",
        "state out", "click tile-1 0.5 0.5 1 ctrl", "wait 300", "state control",
    ];
    common::run(&root, &steps, &[]);
    let both = root.state("both");
    assert_eq!(both["selected"], json!([0, 2]), "⌘ takes C in beside A\n{}", root.said());
    assert!(both["popup"].is_null(), "and opens no menu: {}", both["popup"]);
    assert_eq!(root.state("out")["selected"], json!([0]), "⌘ again takes it out");
    // Twin: ⌃ held on a press is no command key on a Mac, the tile pressed alone.
    assert_eq!(root.state("control")["selected"], json!([1]));
}

#[test]
fn a_filter_hiding_the_pick_leaves_none_picked_and_export_takes_every_photo_it_shows() {
    let root = Root::new("chrome-filter-export");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2500", "select 0", "medal 1", "select 2", "medal 1", "wait 400", "context filter", "context pick 1", "wait 400", "state kept", "context filter",
        "context pick 0", "wait 300", "select 1", "wait 300", "live Export", "state bare", "context filter", "context pick 1", "wait 400", "live Export",
        "state filtered", "click export 0.5 0.5", "wait 1500", "state sheet",
    ];
    common::run(&root, &steps, &[]);
    let (bare, filtered, sheet) = (root.state("bare"), root.state("filtered"), root.state("sheet"));
    assert_eq!(filtered["selected"], json!([]), "B hidden by the gold filter, no photo is picked in its place\n{}", root.said());
    // Twin: a filter showing the pick keeps it, alone.
    assert_eq!(root.state("kept")["selected"], json!([2]));
    assert_eq!(filtered["shown_photos"], json!(["A.tif", "C.tif"]));
    assert_eq!(lived(&filtered), [("Export".to_string(), true), ("Export".to_string(), true)], "live on the pick, then on the filter's photos");
    assert_eq!(menu_item(&filtered, "File", "Export").as_deref(), Some("Export 2 Photos…"), "File counts what it exports: {}", filtered["menus"]);
    // Twin: one photo picked, Export names no count.
    assert_eq!(menu_item(&bare, "File", "Export").as_deref(), Some("Export…"));
    assert_eq!(sheet["sheets"]["export"], true, "EXPORT opens the sheet: {}", sheet["sheets"]);
    assert_eq!(sheet["export"]["lines"]["rows"].as_array().map(Vec::len), Some(2), "on the two gold photos: {}", sheet["export"]["lines"]);
}

#[test]
fn show_the_selected_photo_finds_the_photo_opened_last_with_none_picked() {
    let root = Root::new("chrome-show-opened");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2500", "tap 0 cmd", "wait 300", "live Reveal", "select 2", "edit", "until shown 20000", "back", "wait 1200", "tap 2 cmd", "wait 300",
        "live Reveal", "state back",
    ];
    common::run(&root, &steps, &[]);
    let back = root.state("back");
    assert_eq!(back["selected"], json!([]), "{}", root.said());
    let live = lived(&back);
    assert_eq!(live.get(1), Some(&("Reveal".to_string(), true)), "the photo opened last is found with none picked: {live:?}");
    // Twin: before any opening, nothing picked leaves nothing to find.
    assert_eq!(live.first(), Some(&("Reveal".to_string(), false)));
}

#[test]
fn show_the_selected_photo_finds_the_photo_picked_before_the_one_opened_last() {
    let root = Root::new("chrome-show-picked");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2500", "select 2", "edit", "until shown 20000", "back", "wait 1200", "state back", "tap 0", "wait 300", "state picked", "tap 0 cmd", "wait 300",
        "state none",
    ];
    common::run(&root, &steps, &[]);
    assert_eq!(root.state("back")["revealed"], "C.tif", "back from the editor, the photo left is picked and found\n{}", root.said());
    let picked = root.state("picked");
    assert_eq!((picked["selected"].clone(), picked["revealed"].clone()), (json!([0]), json!("A.tif")), "another picked is found, not the one opened last");
    // Twin: none picked, the photo opened last is found again.
    let none = root.state("none");
    assert_eq!((none["selected"].clone(), none["revealed"].clone()), (json!([]), json!("C.tif")));
}

#[test]
fn a_filter_laid_in_the_editor_keeps_the_open_photo_and_the_gallery_comes_back_on_one_it_shows() {
    let root = Root::new("chrome-filter-editor");
    let frames = common::roll(&root, &["A.tif", "B.tif"]);
    let steps = [
        "wait 2500", "select 1", "medal 3", "select 0", "edit", "until shown 20000", "menu Filter", "wait 400", "state filtered", "set lighting.exposure 0.6",
        "wait 1500", "back", "wait 1200", "state back",
    ];
    common::run(&root, &steps, &[]);
    let filtered = root.state("filtered");
    assert_eq!((filtered["filter"].as_str(), filtered["photo"].as_str()), (Some("Bronze"), Some("A.tif")), "the open photo stays\n{}", root.said());
    assert!((common::kept(&frames[0], "lighting.exposure") - 0.6).abs() < 1e-3, "the edit lands on the photo shown");
    // Twin: the photo the filter keeps took none of it.
    assert!(common::kept(&frames[1], "lighting.exposure").abs() < 1e-3);
    let back = root.state("back");
    assert_eq!((back["photo"].as_str(), back["selected"].clone()), (Some("B.tif"), json!([1])), "back on the photo the filter shows: {back}");
}

#[test]
fn the_oni_trash_s_menus_and_keys_stand_as_2_0_5_laid_them() {
    let root = Root::new("chrome-trash");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = [
        "wait 2500", "context library trash", "state empty", "keys escape", "select 0", "keys cmd-backspace", "wait 1200", "context library trash",
        "state held", "keys escape", "state rest", "click oni-trash-fold 0.5 0.5", "wait 400", "context library trash 0", "state folder", "keys escape",
        "hover oni-trash-fold 0.5 0.5", "wait 600", "state over",
    ];
    common::run(&root, &steps, &[]);
    let open = ("Open".to_string(), Some("folder-open".to_string()), false);
    assert_eq!(lines(&root.state("empty")), std::slice::from_ref(&open), "an empty trash offers Open alone\n{}", root.said());
    // Twin: holding a photo, Restore All… follows with no rule between.
    assert_eq!(lines(&root.state("held")), [open, ("Restore All…".into(), Some("undo".into()), false)]);
    let folder = lines(&root.state("folder"));
    let words: Vec<&str> = folder.iter().map(|l| l.0.as_str()).collect();
    assert_eq!(words, ["Open the ONI Trash", "Restore Photo", "Show in Finder"], "{folder:?}");
    assert_eq!(folder.iter().map(|l| l.2).collect::<Vec<_>>(), [false, false, true], "the rule parts Show in Finder alone");
    assert_eq!(folder[2].1.as_deref(), Some("folder-search"), "a folder under a magnifier, as every Show in Finder");
    let key = |s: &Value| s["probes"]["oni-trash-restore"][2].as_f64().unwrap_or(0.0);
    assert_eq!(key(&root.state("rest")), 0.0, "at rest the key takes no room from the row's words: {}", root.state("rest")["probes"]["oni-trash-restore"]);
    // Twin: under the hand it stands.
    assert!(key(&root.state("over")) > 0.0, "{}", root.state("over")["probes"]["oni-trash-restore"]);
}

#[test]
fn the_projects_filter_offers_the_medals_alone_and_their_column_stacks_the_first_photos() {
    let root = Root::new("chrome-projects");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let mut s = common::sidecar(&frames[0]);
    s.film = Some(oni_settings::Film { camera_body: Some("Leica M6".into()), ..oni_settings::Film::new("Trip") });
    oni_settings::sidecar::write(&s, &frames[0], oni_settings::sidecar::WriteOptions::default()).unwrap();
    let steps = [
        "wait 2500", "context filter", "state archive", "keys escape", "select 0 1", "project new", "wait 400", "project empty", "wait 400", "project tab on",
        "wait 800", "click project-filter 0.5 0.5", "wait 300", "state rating", "context pick 2", "wait 300", "state silver", "click project-filter 0.5 0.5",
        "wait 300", "context pick 0", "wait 300", "project open 0", "wait 800", "state stack", "project open 1", "wait 800", "state empty",
    ];
    common::run(&root, &steps, &[]);
    let words = |s: &Value| lines(s).into_iter().map(|l| l.0).collect::<Vec<_>>();
    assert_eq!(words(&root.state("rating")), ["All Photos", "Gold", "Silver", "Bronze"], "beside the projects, the medals\n{}", root.said());
    // Twin: the archive's own filter offers the bodies too.
    assert!(words(&root.state("archive")).contains(&"Leica M6".to_string()), "{:?}", words(&root.state("archive")));
    assert_eq!(root.state("silver")["filter"], "Silver");
    let probe = |s: &str| root.state(s)["probes"]["project-stack"].clone();
    let h = number(&probe("stack")[3]);
    // The card spans the column less 24 points a side, three by two: 195 high, 8 above it and 24 under it.
    assert_eq!(h, 227.0, "{}", probe("stack"));
    // Twin: a square card would stand 324 points.
    assert_ne!(h, 324.0);
    assert_eq!(number(&probe("empty")[3]), 227.0, "an empty project keeps the card, a roll of film on it");
}

#[test]
fn a_photo_out_of_reach_greys_its_tile() {
    let root = Root::new("chrome-grey");
    common::roll(&root, &["A.tif"]);
    std::fs::create_dir_all(root.support()).unwrap();
    oni_library::places::Places { version: oni_library::places::VERSION, places: Vec::new() }.save(&root.support()).unwrap();
    let other = root.scans().parent().unwrap().join("Other");
    std::fs::create_dir_all(&other).unwrap();
    oni_fixtures::tiff::pixels_tiff(&other.join("C.tif"), 96, 64, |_, _| [0.8, 0.35, 0.15]);
    common::prepared(&[other.join("C.tif")]);
    let shot = |n: &str| root.support().join(format!("{n}.png"));
    let into = format!("folder {}", other.display());
    let (here, gone) = (format!("shot {}", shot("here").display()), format!("shot {}", shot("gone").display()));
    common::run(&root, &["wait 2000", &into, "wait 3000", &here, "state here"], &[]);
    std::fs::rename(&other, other.with_file_name("Moved")).unwrap();
    common::run(&root, &["wait 2000", &into, "until lead 5000", "wait 1500", &gone, "state gone"], &[]);
    // The widest spread between channels over the tile's middle, in 8-bit levels.
    let chroma = |n: &str| {
        let image = image::open(shot(n)).unwrap_or_else(|e| panic!("{n} not shot: {e}\n{}", root.said())).to_rgba8();
        let (b, scale) = (root.state(n)["probes"]["tile-0"].clone(), f64::from(image.width()) / 1600.0);
        let (cx, cy) = ((number(&b[0]) + number(&b[2]) / 2.0) * scale, (number(&b[1]) + number(&b[3]) / 2.0) * scale);
        let pixel = |dx: f64, dy: f64| image.get_pixel((cx + dx * scale) as u32, (cy + dy * scale) as u32).0;
        let spread = |p: [u8; 4]| p[..3].iter().max().unwrap() - p[..3].iter().min().unwrap();
        (-8..=8).flat_map(|x| (-8..=8).map(move |y| (x, y))).map(|(x, y)| spread(pixel(f64::from(x), f64::from(y)))).max().unwrap_or(0)
    };
    assert!(chroma("gone") <= 2, "a folder gone greys its photo's tile: {}\n{}", chroma("gone"), root.said());
    // Twin: in reach, the same tile shows its colour.
    assert!(chroma("here") > 20, "{}", chroma("here"));
}

#[test]
fn the_report_s_switch_wraps_its_words_inside_the_sheet() {
    let root = Root::new("chrome-report");
    common::roll(&root, &["A.tif"]);
    common::run(&root, &["wait 2500", "menu ReportProblem", "wait 800", "state report"], &[]);
    let report = root.state("report");
    let (card, log) = (&report["probes"]["report-card"], &report["probes"]["report-log"]);
    // The switch, 26 points high, beside words that run past one line at the sheet's width.
    assert!(card.is_array() && log.is_array(), "{}\n{}", report["probes"], root.said());
    let right = |b: &Value| number(&b[0]) + number(&b[2]);
    assert!(right(log) <= right(card) - 24.0, "the switch's words end inside the card's margin: {log} in {card}");
    // Twin: one line would stand a switch's height; its words take two.
    assert!(number(&log[3]) > 26.0, "{log}");
}
