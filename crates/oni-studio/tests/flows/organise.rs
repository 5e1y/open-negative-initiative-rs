//! The Projects tab and the ONI Trash as the gallery lays them: every project holding photos under its name, the column
//! describing the project ringed or picked; the projects' tree gathering rows under ⌘ and ⇧, one tile menu on them; a
//! tile's menu counting what it reaches; the trash banded by folder, its rows lit as pressed and its one key.

use crate::common::{self, Root};
use serde_json::{Value, json};

/// The gallery's bands as (title, photos by name).
fn bands(state: &Value) -> Vec<(String, Vec<String>)> {
    let names = |b: &Value| b["photos"].as_array().into_iter().flatten().filter_map(|p| p.as_str().map(String::from)).collect();
    state["bands"].as_array().into_iter().flatten().map(|b| (b["title"].as_str().unwrap_or_default().to_string(), names(b))).collect()
}

fn band(title: &str, photos: &[&str]) -> (String, Vec<String>) {
    (title.to_string(), photos.iter().map(|p| p.to_string()).collect())
}

#[test]
fn the_projects_tab_lays_every_project_holding_photos_under_its_name_newest_first() {
    let root = Root::new("organise-surface");
    common::roll(&root, &["A.tif", "B.tif", "C.tif", "D.tif"]);
    let steps = [
        "wait 2000", "select 0 1", "project new", "wait 400", "project rename Old", "wait 400", "select 2", "project new", "wait 400",
        "project rename New", "wait 400", "project empty", "wait 400", "state archive", "project tab on", "wait 1000", "state surface",
        "project open 1", "wait 400", "state ringed", "click tile-2 0.5 0.5", "wait 400", "state picked", "click gallery 0.5 0.97", "wait 400",
        "state none", "select 0", "medal 1", "wait 400", "filter", "filter", "filter", "wait 600", "state gold", "project tab off", "wait 1000",
        "state back",
    ];
    common::run(&root, &steps, &[]);

    let archive = root.state("archive");
    assert_eq!((archive["project"].as_bool(), archive["column"]["project_tab"].as_bool()), (Some(false), Some(false)), "New Project leaves the Archive's tab");
    let surface = root.state("surface");
    assert_eq!(surface["projects"].as_array().map(Vec::len), Some(3), "twin: three projects, one empty\n{}", root.said());
    assert_eq!(bands(&surface), [band("New", &["C.tif"]), band("Old", &["A.tif", "B.tif"])], "the newest first, the empty one left out: {surface}");
    assert_eq!(surface["column"]["project_tab"], true, "the tab shows the projects");
    assert_eq!(root.state("ringed")["project_info"]["name"], "New", "the column describes the project ringed");
    let picked = root.state("picked");
    assert_eq!((picked["selected"].clone(), picked["project_info"]["name"].clone()), (json!([2]), json!("Old")), "a tile picked: its project\n{}", root.said());
    let none = root.state("none");
    assert_eq!((none["project"].as_bool(), none["project_info"].is_null()), (Some(true), true), "neither ringed nor picked: Select a project");
    assert_eq!(bands(&root.state("gold")), [band("New", &["C.tif"])], "the medal filter keeps its photos in their band");
    let back = root.state("back");
    assert_eq!((back["project"].as_bool(), back["bands"].is_null()), (Some(false), true), "the Archive's tab gives the folder back");
    assert_eq!(back["shown_photos"], json!(["C.tif"]), "the filter kept: {back}");
}

#[test]
fn the_tree_gathers_rows_under_command_and_shift_and_one_menu_acts_on_them() {
    let root = Root::new("organise-tree");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000", "select 0", "medal 1", "wait 300", "select 0 1 2", "project new", "wait 400", "project rename Trip", "wait 400", "project tab on",
        "wait 800", "project fold 0", "wait 400", "context library project-row 1", "wait 300", "state plain", "context library project-row 3 cmd",
        "wait 300", "state commanded", "context library project-row 2 shift", "wait 300", "state shifted", "context library project-menu 1", "state menu",
        "keys escape", "context library project-row 2", "wait 300", "state again", "context tile 0", "state tile",
    ];
    common::run(&root, &steps, &[]);

    let plain = root.state("plain");
    assert_eq!(plain["selected"], json!([0]), "a plain press picks its photo alone\n{}", root.said());
    let rows = plain["column"]["project_rows"].clone();
    assert_eq!(rows, json!([["Trip", "3", false], ["A.tif", "Gold", true], ["B.tif", "", false], ["C.tif", "", false]]), "each photo's medal in words: {rows}");
    assert_eq!(root.state("commanded")["selected"], json!([0, 2]), "⌘ adds C, the row pressed before joining it");
    assert_eq!(root.state("shifted")["selected"], json!([0, 1, 2]), "⇧ reaches from C to B");
    let menu = root.state("menu");
    let lines: Vec<&str> = menu["popup"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    assert!(lines.contains(&"Export… (3 photos)"), "one menu on the three rows gathered: {lines:?}");
    assert!(!lines.contains(&"Edit"), "Edit opens one photo, never offered over rows gathered: {lines:?}");
    let tile: Vec<String> = root.state("tile")["popup"].as_array().into_iter().flatten().filter_map(|l| l.as_str().map(String::from)).collect();
    assert_eq!(tile.first().map(String::as_str), Some("Edit"), "twin: a tile's menu on its photo alone offers it first: {tile:?}");
    assert_eq!(root.state("again")["selected"], json!([1]), "twin: a plain press lets the gathered rows go");
}

#[test]
fn a_tile_s_menu_counts_what_it_reaches_and_offers_the_projects_its_photos_leave() {
    let root = Root::new("organise-menu");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let mut s = common::sidecar(&frames[0]);
    s.film = Some(oni_settings::Film::new("Trip"));
    oni_settings::sidecar::write(&s, &frames[0], oni_settings::sidecar::WriteOptions::default()).unwrap();
    let steps = [
        "wait 2000", "select 0", "project new", "wait 300", "project rename One", "wait 300", "select 1", "project new", "wait 300", "project rename Two",
        "wait 300", "select 0 1 2", "context tile 0", "state menu", "context pick 7", "context sub 1", "wait 800", "state removed", "select 2",
        "context tile 2", "state lone",
    ];
    common::run(&root, &steps, &[]);

    let menu = root.state("menu");
    let lines: Vec<&str> = menu["popup"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let counted = ["Paste Settings (3 photos)", "Move into a New Roll… (3 photos)", "Ungroup", "New Project from 3 Photos", "Remove from Project"];
    assert!(counted.iter().all(|l| lines.contains(l)), "{lines:?}\n{}", root.said());
    let off = menu["popup_off"].clone();
    assert!(!off.as_array().into_iter().flatten().any(|l| l == "Ungroup" || l == "Move into a New Roll… (3 photos)"), "A on a roll, every photo here: {off}");
    let subs = menu["column"]["popup_subs"].clone();
    assert_eq!(subs, json!([["Add to Project", ["One", "Two"]], ["Remove from Project", ["One", "Two"]]]), "the projects the photos sit in");
    let file = oni_library::project::load(&root.support());
    let sizes: Vec<usize> = file.projects.iter().map(|p| p.members.len()).collect();
    assert_eq!(sizes, [1, 0], "B left Two alone, One keeps A: {}", root.said());
    let lone = root.state("lone");
    let off = lone["popup_off"].as_array().cloned().unwrap_or_default();
    assert!(off.iter().any(|l| l == "Ungroup"), "twin: C on no roll, Ungroup greyed: {off:?}");
    assert_eq!(lone["column"]["popup_subs"], json!([["Add to Project", ["One", "Two"]]]), "twin: C in no project, nothing to leave");
}

#[test]
fn the_trash_bands_its_folders_lights_the_row_pressed_and_shows_one_key() {
    let root = Root::new("organise-trash");
    common::roll(&root, &["A.tif", "B.tif"]);
    let other = root.scans().join("Other");
    std::fs::create_dir(&other).unwrap();
    oni_fixtures::tiff::linear_tiff(&other.join("C.tif"), 96, 64, 0.5);
    common::prepared(&[other.join("C.tif")]);
    let (into, back) = (format!("folder {}", other.display()), format!("folder {}", root.scans().display()));
    let steps = [
        "wait 2000", &into, "wait 800", "select 0", "keys cmd-backspace", "wait 1200", &back, "wait 800", "select 0", "keys cmd-backspace", "wait 1200",
        "trash-view", "wait 600", "state trash", "context library trash-row", "wait 300", "state own", "select 0", "wait 300", "state picked",
        "context library trash-row 1", "wait 300", "state folder", "trash-view", "wait 400", "state closed",
    ];
    common::run(&root, &steps, &[]);

    let trash = root.state("trash");
    assert_eq!(bands(&trash), [band("Scans", &["A.tif"]), band("Other", &["C.tif"])], "a band a folder, the latest deletion first\n{}", root.said());
    assert_eq!(trash["selected"], json!([]), "the trash opens with none picked");
    assert_eq!((trash["column"]["trash"]["key"].clone(), trash["column"]["trash"]["own_picked"].clone()), (json!("Restore All…"), json!(false)));
    let own = root.state("own")["column"]["trash"].clone();
    assert_eq!(own["own_picked"], true, "its own row lit once pressed: {own}");
    assert_eq!(root.state("picked")["column"]["trash"]["key"], "Restore Photo", "a photo picked: the key restores it");
    let folder = root.state("folder")["column"]["trash"].clone();
    let lit: Vec<(String, bool)> = folder["folders"].as_array().into_iter().flatten().map(|f| (f["name"].as_str().unwrap_or_default().into(), f["picked"] == true)).collect();
    assert_eq!(lit, [("Scans".to_string(), false), ("Other".to_string(), true)], "the folder's row pressed lit alone: {folder}");
    assert_eq!(folder["own_picked"], false, "twin: the trash's own row no longer lit");
    let lit: Vec<Value> = folder["folders"].as_array().into_iter().flatten().map(|f| f["lit"].clone()).collect();
    assert_eq!((lit, folder["own_lit"].clone()), (vec![Value::Null, json!("Held")], json!("Selected")), "the folder pressed held, the trash's own row selected");
    assert_eq!(own["own_lit"], "Selected", "its own row pressed: selected, as while the trash shows");
    assert!(root.state("closed")["bands"].is_null(), "twin: closed, the folder lays no band");
}

/// The ONI Trash is no roll: over a roll waiting on Prepare it keeps its own column alone, the film step gone.
#[test]
fn the_trash_over_a_roll_never_prepared_shows_its_column_alone() {
    let root = Root::new("organise-trash-unprepared");
    for (i, name) in ["A.tif", "B.tif"].iter().enumerate() {
        oni_fixtures::tiff::linear_tiff(&root.scans().join(name), 96, 64, 1.0 - 0.2 * i as f32);
    }
    let steps = ["wait 2000", "state roll", "select 0", "keys cmd-backspace", "wait 1200", "trash-view", "wait 600", "state trash"];
    common::run(&root, &steps, &[]);
    let column = |name: &str| root.state(name)["column"]["trash"]["prepare_column"].clone();
    assert_eq!(column("roll"), json!(true), "twin: the roll never prepared shows its film step\n{}", root.said());
    let trash = root.state("trash");
    assert_eq!((column("trash"), trash["side"].clone()), (json!(false), json!("Trash")), "the trash shows its column alone");
}

#[test]
fn new_project_from_one_photo_on_the_projects_tab_takes_it() {
    let root = Root::new("organise-new-from-one");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000", "select 0 1", "project new", "wait 400", "project rename Trip", "wait 400", "project tab on", "wait 800", "tap 0", "wait 300",
        "context tile 0", "state menu", "context pick 5", "wait 600", "project empty", "wait 400",
    ];
    common::run(&root, &steps, &[]);

    let menu = root.state("menu");
    assert_eq!(menu["popup"][5], "New Project from This Photo", "the line picked: {}\n{}", menu["popup"], root.said());
    let file = oni_library::project::load(&root.support());
    let named = |p: &oni_library::project::Project| p.members.iter().filter_map(|m| m.path.as_deref()).map(oni_library::paths::name).collect::<Vec<_>>();
    let held: Vec<Vec<String>> = file.projects.iter().map(named).collect();
    assert_eq!(held, [vec!["B.tif".to_string()], vec!["A.tif".to_string()], vec![]], "A taken from Trip into the new project: {held:?}");
    assert!(held[2].is_empty(), "twin: the column's key makes its project empty whatever is picked");
}

#[test]
fn only_a_project_s_photos_start_a_drag_and_the_tree_s_rows_carry_a_badge() {
    let root = Root::new("organise-drags");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000", "select 0 1 2", "project new", "wait 400", "project rename Trip", "wait 400", "hold-on tile-0 0.5 0.5 0.5 1.5", "wait 400",
        "state archive", "let-go", "wait 400", "project tab on", "wait 800", "hold-on tile-0 0.5 0.5 0.5 1.5", "wait 400", "state surface", "let-go",
        "wait 400", "project fold 0", "wait 400", "hold-on project-tree-1 0.5 0.5 0.5 1.5", "wait 400", "state tree", "let-go", "wait 400",
    ];
    common::run(&root, &steps, &[]);

    let drawn = |s: &Value, probe: &str| s["probes"].get(probe).is_some();
    let archive = root.state("archive");
    assert_eq!((archive["dragging"].clone(), drawn(&archive, "drag-ghost")), (json!(false), false), "the archive starts no drag\n{}", root.said());
    let surface = root.state("surface");
    assert_eq!((surface["dragging"].clone(), drawn(&surface, "drag-ghost")), (json!(true), true), "twin: a project's tile drags its ghost");
    let tree = root.state("tree");
    assert_eq!((tree["dragging"].clone(), drawn(&tree, "drag-chip"), drawn(&tree, "drag-ghost")), (json!(true), true, false), "a tree row carries its badge");
}

/// The gestures a tree row's menu lays on rows gathered say the photo whose original is gone, under their own names.
#[test]
fn a_reset_and_an_ungroup_on_rows_gathered_say_the_photo_whose_original_is_gone() {
    let root = Root::new("organise-left-out");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    for f in &frames[..2] {
        let mut s = common::sidecar(f);
        s.film = Some(oni_settings::Film::new("Trip"));
        oni_settings::sidecar::write(&s, f, oni_settings::sidecar::WriteOptions::default()).unwrap();
    }
    // B.tif leaves once its project is made, as a move in the Finder would take it.
    let (flag, gone) = (root.state_file("made"), frames[1].clone());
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
        "wait 2000", "select 0", "edit", "until shown 4000", "set lighting.exposure 0.8", "wait 600", "back", "wait 800", "select 0 1 2", "project new",
        "wait 400", "state made", "wait 1500", "project tab on", "wait 800", "project fold 0", "wait 400", "context library project-row 1", "wait 300",
        "context library project-row 2 cmd", "wait 300", "context library project-menu 1", "state menu", "context pick 9", "wait 1000", "state reset",
        "context library project-menu 1", "state again", "context pick 3", "wait 1000", "state ungrouped",
    ];
    common::run(&root, &steps, &[]);
    assert!(mover.join().unwrap(), "B.tif moved away");

    let line = |state: &str, k: usize| root.state(state)["popup"][k].as_str().unwrap_or_default().to_string();
    assert_eq!((line("menu", 9), line("again", 3)), ("Reset Settings (2 photos)".into(), "Ungroup (2 photos)".into()), "{}", root.said());
    let told = |state: &str| (root.state(state)["notice_title"].clone(), root.state(state)["notice"].as_str().is_some_and(|w| w.contains("One photo was left out")));
    assert_eq!(told("reset"), (json!("Reset Settings"), true), "the reset says B left out: {}", root.state("reset")["notice"]);
    assert_eq!(told("ungrouped"), (json!("Ungroup"), true), "so does the ungroup: {}", root.state("ungrouped")["notice"]);
    let exposure = oni_params::get("lighting.exposure").and_then(|p| p.slider()).map(|s| s.knob.get(&common::sidecar(&frames[0])));
    assert_eq!(exposure, Some(0.0), "twin: A, whose original is there, reset");
    assert!(common::sidecar(&frames[0]).film.is_none(), "twin: A out of its roll's group");
}

#[test]
fn a_roll_listed_again_under_the_editor_keeps_the_photo_it_shows_until_the_gallery_comes_back() {
    let root = Root::new("organise-kept-open");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    // C.tif leaves while the editor shows it, as a move in the Finder would take it.
    let (flag, gone) = (root.state_file("opened"), frames[2].clone());
    let mover = std::thread::spawn(move || {
        for _ in 0..400 {
            if flag.exists() {
                return std::fs::remove_file(&gone).is_ok();
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        false
    });
    let steps = ["wait 2000", "select 2", "edit", "until shown 4000", "state opened", "wait 1500", "reset-roll", "wait 800", "state reset", "back", "wait 1500", "state back"];
    common::run(&root, &steps, &[]);
    assert!(mover.join().unwrap(), "C.tif moved away");

    let reset = root.state("reset");
    assert_eq!((reset["photo"].clone(), reset["editing"].clone()), (json!("C.tif"), json!(true)), "the editor's photo stays under it\n{}", root.said());
    assert_eq!(reset["photos"], json!(["A.tif", "B.tif", "C.tif"]), "listed last, as the folder no longer holds it");
    assert_eq!(root.state("back")["photos"], json!(["A.tif", "B.tif"]), "twin: back in the gallery, it is let go\n{}", root.said());
}
