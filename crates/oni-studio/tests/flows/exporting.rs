//! The export's flows: what its surface lets through, what it writes beside the originals, and what a paste just laid.

use crate::common::{self, Root};
use std::path::Path;

/// The mean of a file's channels, 0 to 1.
fn mean(file: &Path) -> f64 {
    let image = image::open(file).unwrap_or_else(|e| panic!("{}: {e}", file.display())).into_rgb16();
    image.pixels().flat_map(|p| p.0).map(|v| v as f64 / 65535.0).sum::<f64>() / (image.len() as f64)
}

#[test]
fn the_export_surface_lets_no_key_or_menu_reach_the_photo_it_covers() {
    let root = Root::new("export-cover");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = [
        "wait 2000",
        "edit",
        "until shown 4000",
        "menu Mirror",
        "wait 300",
        "state mirrored",
        "export-sheet",
        "wait 300",
        "keys cmd-z",
        "menu Undo",
        "menu Mirror",
        "menu ResetSettings",
        "keys right",
        "wait 600",
        "state covered",
        "keys escape",
        "wait 300",
        "state left",
        "keys cmd-z",
        "wait 400",
        "state undone",
    ];
    common::run(&root, &steps, &[]);

    let mirrored = |n: &str| root.state(n)["geometry"]["mirrored"].as_bool();
    assert_eq!(mirrored("mirrored"), Some(true), "Mirror turns the photo");
    let covered = root.state("covered");
    assert_eq!(covered["sheets"]["export"], true, "the export surface is up");
    assert_eq!((mirrored("covered"), covered["index"].as_u64()), (Some(true), Some(0)), "neither ⌘Z, Mirror, Reset nor → reaches the photo under it");
    let left = root.state("left");
    assert_eq!((left["sheets"]["export"].as_bool(), left["editing"].as_bool()), (Some(false), Some(true)), "Escape leaves the surface for the editor");
    assert_eq!(mirrored("undone"), Some(false), "twin: the surface gone, ⌘Z takes the mirror back");
}

#[test]
fn an_export_landing_on_its_originals_takes_a_number_and_leaves_them_whole() {
    let root = Root::new("export-numbered");
    let frames = common::roll(&root, &["A.tiff", "B.tiff"]);
    let before: Vec<Vec<u8>> = frames.iter().map(|f| std::fs::read(f).unwrap()).collect();
    let into = format!("export {}", root.scans().display());
    let steps = ["wait 2000", "export-set format 0", "select 0 1", &into, "wait 300", "until exported 30000", "wait 300", "state done"];
    common::run(&root, &steps, &[]);
    let done = root.state("done");
    assert_eq!(done["notice"], "Export\n2 photos exported", "the export's end counts what it wrote");
    assert_eq!(done["notice_key"], "Show in Finder", "its key shows where the files landed");

    let after: Vec<Vec<u8>> = frames.iter().map(|f| std::fs::read(f).unwrap()).collect();
    assert!(before == after, "the originals keep every byte");
    let tiffs: Vec<String> = std::fs::read_dir(root.scans()).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".tiff")).collect();
    assert_eq!(tiffs.len(), 4, "twin: the export wrote its two files beside them, each under a number: {tiffs:?}\n{}", root.said());
}

#[test]
fn a_paste_on_the_roll_is_one_step_and_an_export_right_after_writes_what_it_laid() {
    let root = Root::new("paste-export");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let out = root.scans().parent().unwrap().join("Out");
    std::fs::create_dir_all(&out).unwrap();
    let export = |n: &str| format!("export {}", out.join(format!("{n}.tif")).display());
    let (early, pasted, undone) = (export("early"), export("pasted"), export("undone"));
    let steps = [
        "wait 2000",
        "export-set format 0",
        "edit",
        "until shown 4000",
        "set lighting.exposure 1",
        "wait 800",
        "copy",
        // The drive held, the hand walks on and exports while the paste's photos are still being written.
        "slow-drive 1500",
        "keys cmd-alt-v",
        "walk 1",
        &early,
        "state writing",
        "slow-drive 0",
        "until written 30000",
        "walk 1",
        &pasted,
        "wait 300",
        "until exported 30000",
        "keys cmd-z",
        "wait 800",
        &undone,
        "wait 300",
        "until exported 30000",
    ];
    common::run(&root, &steps, &[]);

    let writing = root.state("writing");
    assert_eq!(writing["index"], 0, "no photo opens while the paste's photos are written, as it would show them unpasted");
    assert!(writing["notice"].is_string() && !out.join("early.tif").exists(), "nor does an export read them, said so: {}", writing["notice"]);
    let (pasted, undone) = (mean(&out.join("pasted.tif")), mean(&out.join("undone.tif")));
    assert!(pasted > undone * 1.3, "B exported right after the paste is a stop brighter than once it is undone: {pasted} against {undone}");
    let kept: Vec<f64> = frames.iter().map(|f| common::kept(f, "lighting.exposure")).collect();
    assert!(kept[0] > 0.9 && kept[1..].iter().all(|e| e.abs() < 1e-6), "one ⌘Z takes the paste off the roll, A keeping its own move: {kept:?}");
}

#[test]
fn the_gold_filter_then_select_all_exports_the_gold_photos_alone() {
    let root = Root::new("export-gold");
    common::roll(&root, &["A.tif", "B.tif", "C.tif", "D.tif"]);
    let out = root.scans().parent().unwrap().join("Out");
    std::fs::create_dir_all(&out).unwrap();
    let into = format!("export {}", out.display());
    let steps = [
        "wait 2000",
        "select 0 2",
        "medal 1",
        "select 1",
        "filter",
        "filter",
        "filter",
        "keys cmd-a",
        "wait 300",
        "state gold",
        &into,
        "wait 300",
        "until exported 30000",
        "filter",
        "keys cmd-a",
        "wait 300",
        "state all",
    ];
    common::run(&root, &steps, &[]);

    let selected = |n: &str| root.state(n)["selected"].as_array().map_or(0, Vec::len);
    assert_eq!(selected("gold"), 2, "⌘A under the gold filter picks the two gold photos");
    let mut stems: Vec<String> = std::fs::read_dir(&out).unwrap().flatten().filter_map(|e| e.path().file_stem().map(|s| s.to_string_lossy().into_owned())).collect();
    stems.sort();
    assert_eq!(stems, ["A", "C"], "the export writes the gold photos alone");
    assert_eq!(selected("all"), 4, "twin: the filter off, ⌘A picks every photo");
}

#[test]
fn an_export_makes_a_folder_named_but_missing_and_a_folder_locked_fails_naming_its_frame() {
    let root = Root::new("export-folders");
    common::roll(&root, &["A.tif", "B.tif"]);
    let (made, locked) = (root.scans().parent().unwrap().join("Out").join("Made"), root.scans().parent().unwrap().join("Locked"));
    std::fs::create_dir(&locked).unwrap();
    std::fs::set_permissions(&locked, std::os::unix::fs::PermissionsExt::from_mode(0o555)).unwrap();
    let (into_made, into_locked) = (format!("export {}", made.display()), format!("export {}", locked.display()));
    let steps = ["wait 2000", "select 0 1", &into_made, "wait 300", "until exported 30000", "wait 300", &into_locked, "wait 300", "until exported 30000", "wait 300", "state locked"];
    common::run(&root, &steps, &[]);
    std::fs::set_permissions(&locked, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();

    assert_eq!(std::fs::read_dir(&made).map(|d| d.count()).unwrap_or_default(), 2, "the folder named is made and both photos written in it\n{}", root.said());
    let (locked_state, notice) = (root.state("locked"), root.state("locked")["notice"].as_str().unwrap_or_default().to_string());
    assert!(notice.starts_with("Export Failed\nA.tif: "), "a folder that cannot be written fails, naming the frame: {notice}");
    assert!(locked_state["notice_key"].is_null(), "twin: no file written, no Show in Finder");
    assert_eq!(std::fs::read_dir(&locked).unwrap().count(), 0, "twin: nothing lands in it");
}

#[test]
fn an_export_invites_to_share_until_its_don_t_show_again_and_settings_brings_it_back() {
    let root = Root::new("export-invite");
    common::roll(&root, &["A.tif"]);
    let out = |n: &str| format!("export {}", root.scans().parent().unwrap().join(n).display());
    let (one, two, three) = (out("One"), out("Two"), out("Three"));
    let written = |into: &str| -> Vec<String> { [into, "wait 300", "until exported 30000", "wait 300"].map(String::from).to_vec() };
    let mut steps: Vec<String> = ["wait 2000", "select 0"].map(String::from).to_vec();
    steps.extend(written(&one));
    steps.extend(["state invited", "click invite-hide 0.5 0.5", "wait 300", "state hidden"].map(String::from));
    steps.extend(written(&two));
    steps.extend(["state quiet", "setting invite 0"].map(String::from));
    steps.extend(written(&three));
    steps.push("state back".into());
    common::run(&root, &steps.iter().map(String::as_str).collect::<Vec<_>>(), &[]);

    let invite = |n: &str| root.state(n)["invite"] == true;
    assert!(invite("invited"), "an export written invites to share");
    assert!(!invite("hidden"), "Don't Show Again hides it at once");
    assert_eq!(root.state("hidden")["selected"], serde_json::json!([0]), "a press on the card never reaches the gallery under it");
    assert!(root.state("quiet")["notice"].is_string() && !invite("quiet"), "the next export tells its notice alone");
    assert!(invite("back"), "Settings brings it back, the next export inviting again");
    assert!(oni_engine::preferences::Preferences::load(&root.support()).export_invite(), "twin: the preference back on");
}

/// The files `folder` holds, by name.
fn files(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder).map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    names.sort();
    names
}

/// The pixels of the one file `folder` holds.
fn sheet_size(folder: &Path) -> (u32, u32) {
    let file = std::fs::read_dir(folder).unwrap().flatten().next().unwrap_or_else(|| panic!("nothing written in {}", folder.display())).path();
    image::image_dimensions(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()))
}

/// A contact sheet is written as its key was pressed: the column read again on other photos while its file is asked lays
/// none of their shapes on it.
#[test]
fn a_contact_sheet_is_written_on_the_shapes_of_the_photos_pressed_whatever_the_column_reads_while_it_is_asked() {
    let root = Root::new("export-sheet-pressed");
    let frames: Vec<std::path::PathBuf> = ["A.tif", "B.tif", "C.tif", "D.tif"].iter().map(|n| root.scans().join(n)).collect();
    for (i, f) in frames.iter().enumerate() {
        let (w, h) = if i < 2 { (96, 64) } else { (64, 96) };
        oni_fixtures::tiff::linear_tiff(f, w, h, 0.8);
    }
    common::prepared(&frames);
    let out = root.scans().parent().unwrap().join("Out");
    let [wide, tall, raced] = ["Wide", "Tall", "Raced"].map(|n| out.join(n));
    [&wide, &tall, &raced].iter().for_each(|d| std::fs::create_dir_all(d).unwrap());
    let sheet_of = |picked: &str| [picked, "export-sheet", "wait 1000", "export-set as 1", "wait 300"].map(String::from).to_vec();
    let written = |into: &Path| [format!("export {}", into.display()), "wait 300".into(), "until exported 30000".into()].to_vec();
    let mut steps: Vec<String> = ["wait 2000", "export-set format 0"].map(String::from).to_vec();
    steps.extend(sheet_of("select 0 1").into_iter().chain(written(&wide)));
    steps.extend(sheet_of("select 2 3").into_iter().chain(written(&tall)));
    steps.extend(sheet_of("select 0 1").into_iter().chain(["click export-go 0.5 0.5", "wait 300", "state asked", "export-sheet"].map(String::from)));
    steps.extend(sheet_of("select 2 3"));
    steps.extend([format!("export-set answer {}", raced.join("Sheet.tiff").display()), "wait 500".into(), "until exported 30000".into()]);
    common::run(&root, &steps.iter().map(String::as_str).collect::<Vec<_>>(), &[]);

    assert_eq!(root.state("asked")["export"]["asking"], true, "the press asks its file\n{}", root.said());
    assert_eq!(files(&raced), ["Sheet.tiff"], "one sheet written where the answer named it\n{}", root.said());
    let (wide, tall, raced) = (sheet_size(&wide), sheet_size(&tall), sheet_size(&raced));
    assert_ne!(wide, tall, "the landscape pair and the portrait pair lay sheets of their own sizes");
    assert_eq!(raced, wide, "the sheet pressed on the landscape pair is laid on their shapes");
    // Twin: laid on what the column read after, it would take the portrait pair's size.
    assert_ne!(raced, tall);
}

/// While the export's file or folder is asked, its key waits: a second press, or ⌘E, starts no other export.
#[test]
fn a_press_while_the_export_is_asked_starts_no_other() {
    let root = Root::new("export-asked-once");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let out = root.scans().parent().unwrap().join("Out");
    std::fs::create_dir_all(&out).unwrap();
    let answer = format!("export-set answer {}", out.display());
    let steps = [
        "wait 2000", "export-set format 0", "select 0 1 2", "export-sheet", "wait 800", "click export-go 0.5 0.5", "wait 300", "state asked",
        "export-set format 1", "click export-go 0.5 0.5", "keys cmd-e", "wait 300", "state pressed", &answer, "wait 500", "until exported 30000",
    ];
    common::run(&root, &steps, &[]);

    let (asked, pressed) = (root.state("asked"), root.state("pressed"));
    assert_eq!(asked["export"]["asking"], true, "the press asks its folder\n{}", root.said());
    assert_eq!((pressed["export"]["asking"].clone(), pressed["sheets"]["export"].clone()), (true.into(), true.into()), "still asked, the column up");
    let written = files(&out);
    assert_eq!(written, ["A.tiff", "B.tiff", "C.tiff"], "the batch pressed first lands whole, in the format it was pressed in\n{}", root.said());
    // Twin: a second batch, pressed once JPEG was chosen, would have written its files.
    assert!(!written.iter().any(|n| n.ends_with(".jpg")), "{written:?}");
}

/// The profile's list takes Escape before its column, and goes with the column that laid it.
#[test]
fn escape_closes_the_profile_list_before_the_column_and_the_list_goes_with_its_column() {
    let root = Root::new("export-profile-list");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = [
        "wait 2000", "select 0 1", "export-sheet", "wait 800", "export-set space 4", "wait 500", "click export-profile 0.5 0.5", "wait 300",
        "state dropped", "stroke escape", "wait 300", "state escaped", "click export-profile 0.5 0.5", "wait 300", "export-sheet", "wait 300",
        "export-sheet", "wait 800", "state reopened",
    ];
    common::run(&root, &steps, &[]);

    let laid = |n: &str| root.state(n)["probes"]["export-profile-menu"].is_array();
    let up = |n: &str| root.state(n)["sheets"]["export"] == true;
    assert!(laid("dropped") && up("dropped"), "the picker drops its list in the column\n{}", root.said());
    assert!(!laid("escaped") && up("escaped"), "Escape closes the list, the column staying");
    assert!(up("reopened") && !laid("reopened"), "the column opened again shows its picker closed");
}
