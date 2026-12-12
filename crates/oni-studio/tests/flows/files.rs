//! What the studio does to the person's files it did not write: an older sidecar migrates on its own and keeps its
//! roll, a Swift roll opened and left keeps what each file says, a newer one is never rewritten, and a sidecar whose
//! original is gone stays as it is; a launch handed no folder shows the one opened last.

use crate::common::{self, Root, number};

const OLD: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../oni-settings/tests/corpus/21-rust/002-DSC_6438.NEF.json");

fn version(sidecar: &std::path::Path) -> i64 {
    let json: serde_json::Value = serde_json::from_slice(&std::fs::read(sidecar).unwrap()).unwrap();
    json["version"].as_i64().unwrap_or_default()
}

#[test]
fn an_older_sidecar_migrates_and_keeps_its_roll() {
    let root = Root::new("migrate");
    let photo = root.scans().join("A.tif");
    oni_fixtures::tiff::graded_tiff(&photo, 96, 64, 1.0);
    let sidecar = root.scans().join("A.tif.json");
    std::fs::copy(OLD, &sidecar).unwrap();
    assert_eq!(version(&sidecar), 21, "twin: the sidecar starts at format 21");
    let steps = ["wait 1500", "edit", "until shown 20000", "state open", "set lighting.contrast 0.2", "wait 600", "back", "wait 800"];
    common::run(&root, &steps, &[]);

    let open = root.state("open");
    assert!(open["editing"] == true && open["failure"].is_null(), "the photo opens: {open}");
    assert_eq!(version(&sidecar), oni_settings::document::VERSION, "written at today's format");
    let kept = common::sidecar(&photo);
    assert_eq!(kept.roll_reference.map(|r| r.id.0.to_string().to_uppercase()).as_deref(), Some("02463EE7-DB88-473D-B0EE-10090DFAA9A6"), "its roll kept");
    assert!((common::kept(&photo, "lighting.contrast") - 0.2).abs() < 1e-6, "and the move made on it");
}

#[test]
fn a_newer_sidecar_is_never_rewritten() {
    let root = Root::new("newer");
    common::roll(&root, &["A.tif", "B.tif"]);
    let (newer, current) = (root.scans().join("A.tif.json"), root.scans().join("B.tif.json"));
    let mut json: serde_json::Value = serde_json::from_slice(&std::fs::read(&newer).unwrap()).unwrap();
    json["version"] = (oni_settings::document::VERSION + 1).into();
    std::fs::write(&newer, serde_json::to_vec_pretty(&json).unwrap()).unwrap();
    let before = (std::fs::read(&newer).unwrap(), std::fs::read(&current).unwrap());
    let moved = ["edit", "until shown 20000", "set lighting.exposure 0.8", "wait 600", "back", "wait 800"];
    let steps: Vec<&str> = ["wait 1500", "select 0"].into_iter().chain(moved).chain(["select 1"]).chain(moved).collect();
    common::run(&root, &steps, &[]);

    assert_eq!(std::fs::read(&newer).unwrap(), before.0, "a newer build's sidecar left to the byte\n{}", root.said());
    assert_ne!(std::fs::read(&current).unwrap(), before.1, "twin: the same move rewrites a sidecar of today's format");
}

#[test]
fn a_sidecar_whose_original_is_gone_is_left_as_it_is() {
    let root = Root::new("missing");
    let frames = common::roll(&root, &["A.tif", "B.tif"]);
    let sidecar = root.scans().join("B.tif.json");
    let before = std::fs::read(&sidecar).unwrap();
    std::fs::remove_file(&frames[1]).unwrap();
    common::run(&root, &["wait 2000", "state gallery", "edit", "until shown 20000", "back", "wait 800"], &[]);

    let gallery = root.state("gallery");
    assert_eq!(gallery["photos"].as_array().map(Vec::len), Some(1), "the gallery shows the photo still there: {}", gallery["photos"]);
    assert_eq!(std::fs::read(&sidecar).ok(), Some(before), "B's sidecar kept to the byte");
}

#[test]
fn a_newer_sidecar_is_neither_trashed_nor_pasted_over() {
    let root = Root::new("newer-refused");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let newer = root.scans().join("A.tif.json");
    let mut json: serde_json::Value = serde_json::from_slice(&std::fs::read(&newer).unwrap()).unwrap();
    json["version"] = (oni_settings::document::VERSION + 1).into();
    std::fs::write(&newer, serde_json::to_vec_pretty(&json).unwrap()).unwrap();
    let before = std::fs::read(&newer).unwrap();
    let trash = ["wait 1500", "select 0", "keys cmd-backspace", "wait 800", "state trash"];
    let paste = ["select 1", "edit", "until shown 20000", "set lighting.exposure 0.6", "wait 800", "copy", "keys cmd-alt-v", "wait 1500", "back", "wait 1500"];
    let steps: Vec<&str> = trash.into_iter().chain(paste).collect();
    common::run(&root, &steps, &[]);

    let state = root.state("trash");
    assert_eq!(state["trashed"], serde_json::json!([]), "a newer build's photo never goes to the ONI Trash: {}", state["trashed"]);
    assert!(state["notice"].is_string(), "the refusal is said: {}", state["notice"]);
    assert_eq!(std::fs::read(&newer).unwrap(), before, "its sidecar left to the byte\n{}", root.said());
    assert!((common::kept(&frames[2], "lighting.exposure") - 0.6).abs() < 1e-6, "twin: the paste reached the roll's other photo");
}

#[test]
fn a_newer_build_s_photo_opens_read_only_and_says_so() {
    let root = Root::new("read-only");
    common::roll(&root, &["A.tif", "B.tif"]);
    let newer = root.scans().join("A.tif.json");
    let mut json: serde_json::Value = serde_json::from_slice(&std::fs::read(&newer).unwrap()).unwrap();
    json["version"] = (oni_settings::document::VERSION + 1).into();
    std::fs::write(&newer, serde_json::to_vec_pretty(&json).unwrap()).unwrap();
    let steps = ["wait 1500", "select 0", "edit", "until shown 20000", "state newer", "walk 1", "until shown 20000", "wait 300", "state current"];
    common::run(&root, &steps, &[]);
    assert_eq!(root.state("newer")["read_only"], true, "a newer build's photo is said read-only\n{}", root.said());
    assert_eq!(root.state("current")["read_only"], false, "twin: a photo of this build's format is not");
}

/// What a sidecar's bytes say, of whatever format: its settings, its label and its import date.
fn said(bytes: &[u8]) -> Option<(oni_settings::PipelineSettings, oni_settings::Medal, Option<oni_settings::Date>)> {
    let (c, _) = oni_settings::migrate::reading(bytes, &oni_settings::migrate::Facts::bare(false), true).ok()?;
    Some((c.document.settings, c.document.label, c.document.imported_at))
}

#[test]
fn a_swift_roll_opened_and_left_moves_no_setting_label_or_date() {
    let root = Root::new("upgrade");
    let corpus = concat!(env!("CARGO_MANIFEST_DIR"), "/../oni-settings/tests/corpus/19-plain");
    let sources = ["047-DSC_6438.NEF.json", "048-DSC_6439.NEF.json", "053-DSC_6444.NEF.json"];
    let sidecars: Vec<_> = ["A", "B", "C"].iter().zip(sources).map(|(n, s)| {
        let photo = root.scans().join(format!("{n}.tif"));
        oni_fixtures::tiff::graded_tiff(&photo, 96, 64, 1.0);
        let sidecar = root.scans().join(format!("{n}.tif.json"));
        std::fs::copy(format!("{corpus}/{s}"), &sidecar).unwrap();
        sidecar
    }).collect();
    let before: Vec<Vec<u8>> = sidecars.iter().map(|f| std::fs::read(f).unwrap()).collect();
    assert!(before.iter().all(|b| said(b).is_some()), "twin: the corpus reads");
    common::run(&root, &["wait 1500", "edit", "until shown 20000", "wait 800", "back", "wait 1500"], &[]);

    for (file, was) in sidecars.iter().zip(&before) {
        assert!(said(was) == said(&std::fs::read(file).unwrap()), "{}: the settings, the label or the import date moved on a mere opening", file.display());
    }
    common::run(&root, &["wait 1500", "edit", "until shown 20000", "set lighting.exposure 0.8", "wait 800", "back", "wait 1500"], &[]);
    assert!(said(&before[0]) != said(&std::fs::read(&sidecars[0]).unwrap()), "twin: a move on the photo is an edit the comparison sees");
}

#[test]
fn a_photo_whose_original_is_gone_says_why_before_any_decode_and_takes_no_hand() {
    let root = Root::new("original-gone");
    let frames = common::roll(&root, &["A.tif", "B.tif"]);
    // B.tif leaves once the gallery listed it, as a move in the Finder would take it, and opens before the watch tells:
    // the read it asks waits while the editor stands on B.tif.
    let (flag, gone) = (root.state_file("listed"), frames[1].clone());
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
        "wait 2000", "state listed", "wait 200", "select 1", "edit", "wait 2500", "state gone", "set lighting.exposure 0.5", "wait 600",
        "state refused", "back", "wait 1500", "state back", "select 0", "edit", "until shown 4000", "state there",
    ];
    common::run(&root, &steps, &[]);
    assert!(mover.join().unwrap(), "B.tif moved away");

    let gone = root.state("gone");
    assert_eq!(gone["failure_says"][0], "“B.tif” cannot be found", "{gone}");
    assert_eq!(gone["photos"], serde_json::json!(["A.tif", "B.tif"]), "the read waits while the editor stands on it: {gone}");
    assert!(gone["failure_says"][1].as_str().is_some_and(|d| d.contains("moved or deleted")), "{}", gone["failure_says"]);
    assert_eq!(number(&root.state("refused")["values"]["lighting.exposure"]), 0.0, "its sliders take no hand");
    assert_eq!(root.state("back")["photos"], serde_json::json!(["A.tif"]), "twin: the read lands as the editor leaves it");
    let there = root.state("there");
    assert!(there["failure"].is_null() && there["failure_says"].is_null(), "twin: a photo there says nothing: {there}");
}

#[test]
fn a_launch_handed_no_folder_shows_the_one_opened_last() {
    let root = Root::new("reopened");
    common::roll(&root, &["a.tif", "b.tif"]);
    common::run(&root, &["state first"], &[]);
    common::run_bare(&root, &["state reopened"]);
    let photos = |n: &str| root.state(n)["photos"].as_array().map_or(0, Vec::len);
    assert_eq!((photos("first"), photos("reopened")), (2, 2), "the folder opened last comes back");
    // Twin: the folder the launch remembers is the one handed to it.
    let kept = oni_engine::preferences::Preferences::load(&root.support());
    assert_eq!(kept.string(oni_engine::preferences::OPENED_FOLDER).map(std::path::PathBuf::from), Some(root.scans()));
}

#[test]
fn a_file_naming_no_profile_offers_its_encoding_and_keeps_the_one_chosen() {
    let root = Root::new("scan-profile");
    let frames = common::roll(&root, &["A.tif", "B.tif"]);
    oni_fixtures::tiff::plain_tiff(&frames[0], 96, 64, 1.0);
    let steps = ["wait 1500", "select 0", "edit", "until shown 20000", "wait 300", "tab roll", "fold Scan Profile", "wait 300", "state offered"];
    let steps: Vec<&str> = steps.into_iter().chain(["click choice-scan.encoding-linear 0.5 0.5", "wait 600", "walk 1", "until shown 20000", "wait 300", "state declared"]).collect();
    common::run(&root, &steps, &[]);
    let offered = |n: &str| root.state(n)["panel"].as_array().unwrap().iter().any(|p| p == "scan.encoding");
    assert!(offered("offered"), "a file naming no profile is offered its encoding\n{}", root.said());
    assert_eq!(common::sidecar(&frames[0]).source_encoding, Some(oni_settings::SourceEncoding::Linear), "Linear chosen is kept");
    assert!(!offered("declared"), "twin: a LinearRaw file names its encoding and is offered none");
}

#[test]
fn a_folder_asked_for_is_looked_at_before_it_opens() {
    let root = Root::new("open-asked");
    common::roll(&root, &["A.tif"]);
    let beside = root.scans().parent().unwrap().to_path_buf();
    let package = beside.join("Old.photoslibrary");
    std::fs::create_dir_all(package.join("originals")).unwrap();
    oni_fixtures::tiff::linear_tiff(&package.join("originals").join("P.tif"), 96, 64, 0.5);
    let other = beside.join("Other");
    std::fs::create_dir(&other).unwrap();
    oni_fixtures::tiff::linear_tiff(&other.join("C.tif"), 96, 64, 0.5);
    let ask = |p: &std::path::Path| format!("context open {}", p.display());
    let (into_package, into_gone, into_other) = (ask(&package.join("originals")), ask(&beside.join("Gone")), ask(&other));
    let steps = ["wait 2000", &into_package, "wait 800", "state package", &into_gone, "wait 800", "state gone", &into_other, "wait 1200", "state other"];
    common::run(&root, &steps, &[]);
    let notice = |name: &str| root.state(name)["notice"].as_str().unwrap_or_default().to_string();
    assert!(notice("package").contains("another app's library"), "a Photos library is left to its app: {}\n{}", notice("package"), root.said());
    assert_eq!(root.state("package")["shown_photos"], serde_json::json!(["A.tif"]), "nothing of it opens");
    assert!(notice("gone").starts_with("Open\nNot found: "), "a folder gone says so under its gesture: {}", notice("gone"));
    assert_eq!(root.state("other")["shown_photos"], serde_json::json!(["C.tif"]), "twin: a plain folder opens");
}

/// A folder of two rolls, A's photo open, Include Them pressed: the roll each photo stands on after, and Roll B's before.
fn joined(name: &str, unprepared: bool) -> (Root, Vec<Option<oni_settings::Id>>, Vec<Option<oni_settings::Id>>) {
    let root = Root::new(name);
    let roll = |folder: &str, names: &[&str]| -> Vec<std::path::PathBuf> {
        let frames: Vec<_> = names.iter().map(|n| root.scans().join(folder).join(n)).collect();
        std::fs::create_dir_all(root.scans().join(folder)).unwrap();
        frames.iter().for_each(|f| oni_fixtures::tiff::linear_tiff(f, 96, 64, 0.8));
        common::prepared(&frames);
        frames
    };
    let (a, b) = (roll("Roll A", &["A1.tif", "A2.tif"]), roll("Roll B", &["B1.tif", "B2.tif"]));
    let left = root.scans().join("Roll A").join("A3.tif");
    if unprepared {
        oni_fixtures::tiff::linear_tiff(&left, 96, 64, 0.8);
    }
    let reference = |f: &std::path::PathBuf| oni_settings::sidecar::read(f, false).ok().and_then(|l| l.settings.roll_reference).map(|r| r.id);
    let before = b.iter().map(reference).collect();
    common::run(&root, &["wait 2500", "select 0", "edit", "until shown 20000", "wait 300", "join-roll", "until written 20000", "wait 500", "state joined"], &[]);
    (root, [a, b, vec![left]].concat().iter().map(reference).collect(), before)
}

/// Include Them reaches the photos of the open roll's own folder never prepared, never another roll's.
#[test]
fn include_them_reaches_the_open_roll_s_own_folder_alone() {
    let (root, rolls, b) = joined("join-scope", false);
    assert_eq!(root.state("joined")["editing"], true, "A1 opens\n{}", root.said());
    assert!(rolls[0].is_some() && rolls[0] != b[0], "the rolls differ: {rolls:?}");
    assert_eq!(rolls[2..4], b[..], "Roll B keeps its own roll");
    // Twin: a photo of A's folder never prepared is left out of A, and Include Them gives it A's roll.
    let (root, rolls, b) = joined("join-scope-left", true);
    assert_eq!(rolls[4], rolls[0], "A3 joins A's roll\n{}", root.said());
    assert_eq!(rolls[2..4], b[..], "and Roll B is still left alone");
}

/// A New Roll carrying a photo whose latest settings a disk refused moves nothing, said under its name; one carrying
/// every frame says nothing.
#[test]
fn a_new_roll_moves_nothing_while_one_of_its_photos_keeps_settings_unsaved() {
    use std::os::unix::fs::PermissionsExt;
    let steps = ["wait 2000", "select 0", "edit", "until shown 20000", "set lighting.exposure 1", "wait 1500", "back", "wait 800", "select 0 1", "new-roll", "wait 2500", "state made"];
    let root = Root::new("new-roll-unsaved");
    common::roll(&root, &["A.tif", "B.tif"]);
    // The roll's folder takes no file: A's sidecar write is refused, and kept unsaved.
    std::fs::set_permissions(root.scans(), std::fs::Permissions::from_mode(0o555)).unwrap();
    common::run(&root, &steps, &[]);
    std::fs::set_permissions(root.scans(), std::fs::Permissions::from_mode(0o755)).unwrap();
    let notice = root.state("made")["notice"].as_str().unwrap_or_default().to_string();
    assert!(notice.starts_with("New Roll\nNothing was moved, as the settings of “A.tif”"), "the refusal names the photo: {notice}\n{}", root.said());
    assert!(root.scans().join("A.tif").exists() && root.scans().join("B.tif").exists(), "nothing moved");
    // Twin: every setting written, the roll carries both frames and says nothing.
    let root = Root::new("new-roll-saved");
    common::roll(&root, &["A.tif", "B.tif"]);
    common::run(&root, &steps, &[]);
    assert!(root.state("made")["notice"].is_null(), "a roll carrying every frame says nothing: {}", root.state("made")["notice"]);
    assert!(!root.scans().join("A.tif").exists(), "A moved into its roll\n{}", root.said());
}
