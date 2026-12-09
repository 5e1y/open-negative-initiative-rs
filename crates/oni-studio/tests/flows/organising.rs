//! The flows that organise and hand over: two photos exported into a folder with their edits, a project made of the
//! selection and renamed then deleted, Settings opened, a choice kept in the preferences, Escape closing it.

use crate::common::{self, Root};
use std::path::Path;

/// An image's mean light, 0 to 1.
fn mean(file: &Path) -> f64 {
    let image = image::open(file).unwrap_or_else(|e| panic!("{} unreadable: {e}", file.display())).to_rgb8();
    image.pixels().map(|p| p.0.iter().map(|&v| v as f64).sum::<f64>() / 765.0).sum::<f64>() / (image.width() * image.height()) as f64
}

#[test]
fn two_photos_export_into_a_folder_with_their_edits() {
    let root = Root::new("export");
    let frames = [root.scans().join("A.tif"), root.scans().join("B.tif")];
    for f in &frames {
        oni_fixtures::tiff::linear_tiff(f, 96, 64, 0.8);
    }
    common::prepared(&frames);
    let out = root.scans().parent().unwrap().join("Out");
    std::fs::create_dir_all(&out).unwrap();
    let to = out.display().to_string();
    let steps = ["wait 2000", "edit", "wait 2500", "set lighting.exposure 1.5", "wait 1000", "back", "wait 1500", "select 0 1", &format!("export {to}"), "wait 8000", "state exported"];
    common::run(&root, &steps, &[]);

    let mut written: Vec<_> = std::fs::read_dir(&out).unwrap().flatten().map(|e| e.path()).collect();
    written.sort();
    let names: Vec<String> = written.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(names.len(), 2, "one file a photo: {names:?}\n{}", root.said());
    assert!(names[0].starts_with('A') && names[1].starts_with('B'), "named after their photos: {names:?}");
    let (a, b) = (mean(&written[0]), mean(&written[1]));
    let image = image::open(&written[0]).unwrap();
    assert!(image.width() >= 64 && image.height() >= 42, "the whole frame written: {}x{}", image.width(), image.height());
    assert!(a > b + 0.05, "A, exposed 1.5 stops more, exports brighter than its twin B, the same frame at rest: {a:.3} against {b:.3}");
}

#[test]
fn a_project_is_made_of_the_selection_renamed_and_deleted() {
    let root = Root::new("projects");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = ["wait 2500", "select 0 2", "project new", "wait 600", "state made", "project rename Holiday", "wait 600", "state renamed"];
    common::run(&root, &steps, &[]);

    let file = oni_library::project::load(&root.support());
    let holiday: Vec<_> = file.projects.iter().filter(|p| p.name == "Holiday").collect();
    assert_eq!(holiday.len(), 1, "the project kept under its new name: {:?}", file.projects.iter().map(|p| &p.name).collect::<Vec<_>>());
    let members: Vec<String> = holiday[0].members.iter().filter_map(|m| m.path.as_deref()).map(|p| Path::new(p).file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(members, ["A.tif", "C.tif"], "made of the selection, B left out");

    let again = Root::new("projects-deleted");
    common::roll(&again, &["A.tif"]);
    common::run(&again, &["wait 2500", "select 0", "project new", "wait 600", "project delete", "wait 600"], &[]);
    assert!(oni_library::project::load(&again.support()).projects.is_empty(), "a project deleted leaves none");
}

#[test]
fn settings_open_keep_a_choice_and_close_on_escape() {
    let root = Root::new("settings");
    common::roll(&root, &["A.tif"]);
    let steps = ["wait 2000", "settings", "wait 400", "state open", "setting keep-zoom 0", "wait 300", "keys escape", "wait 400", "state closed"];
    common::run(&root, &steps, &[]);

    assert_eq!(root.state("open")["sheets"]["settings"], true, "Settings open");
    assert_eq!(root.state("closed")["sheets"]["settings"], false, "Escape closes it");
    let prefs: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(root.support().join("preferences.json")).unwrap()).unwrap();
    assert_eq!(prefs[oni_engine::preferences::KEEP_ZOOM], true, "the choice kept: {prefs}");
}
