//! What the studio says when the disk or a name refuses a gesture: a path not found, a name holding a slash, a folder
//! that cannot be written to; the name said as it is, without the marks that keep it out of the log.

use crate::common::{self, Root};
use std::os::unix::fs::PermissionsExt;

/// The keys typing `name` over a field's text.
fn typed(name: &str) -> Vec<String> {
    ["stroke cmd-a".to_string()].into_iter().chain(name.chars().map(|c| format!("stroke {c}"))).collect()
}

fn notice(root: &Root, n: &str) -> String {
    root.state(n)["notice"].as_str().unwrap_or_default().to_string()
}

#[test]
fn a_path_not_found_is_said_whole_and_an_empty_folder_otherwise() {
    let root = Root::new("told-path");
    common::roll(&root, &["A.tif"]);
    let (gone, empty) = (root.scans().parent().unwrap().join("Gone"), root.scans().parent().unwrap().join("Empty"));
    std::fs::create_dir(&empty).unwrap();
    let (to_gone, to_empty) = (format!("folder {}", gone.display()), format!("folder {}", empty.display()));
    common::run(&root, &["wait 2000", &to_gone, "wait 300", "state gone", &to_empty, "wait 300", "state empty"], &[]);

    assert_eq!(notice(&root, "gone"), format!("Not found: {}", gone.display()), "the path refused is said as it is, its marks gone");
    assert_eq!(notice(&root, "empty"), "No Photo Recognised", "twin: a folder there, holding no photo, says so instead");
    assert!(root.state("gone")["photos"].as_array().is_some_and(|p| p.len() == 1), "the folder open stays open");
}

#[test]
fn a_folder_s_name_holding_a_slash_is_refused_and_says_why() {
    let root = Root::new("told-slash");
    common::roll(&root, &["A.tif"]);
    let mut steps: Vec<String> = ["wait 2000", "context folder Scans", "context pick 1"].map(String::from).into();
    steps.extend(typed("12/06"));
    steps.extend(["stroke enter", "wait 800", "state slash", "context folder Scans", "context pick 1"].map(String::from));
    steps.extend(typed("Juin"));
    steps.extend(["stroke enter", "wait 1200", "state named"].map(String::from));
    common::run(&root, &steps.iter().map(String::as_str).collect::<Vec<_>>(), &[]);

    assert_eq!(notice(&root, "slash"), "A folder's name cannot hold “/”, which separates folders.");
    let parent = root.scans().parent().unwrap().to_path_buf();
    assert!(!parent.join("12").exists(), "no folder is made of the name's first half");
    assert!(parent.join("Juin").join("A.tif").exists(), "twin: a plain name renames the folder: {}", root.said());
}

#[test]
fn a_new_folder_inside_a_folder_that_cannot_be_written_to_is_said() {
    let root = Root::new("told-read-only");
    common::roll(&root, &["A.tif"]);
    let scans = root.scans();
    std::fs::set_permissions(&scans, std::fs::Permissions::from_mode(0o555)).unwrap();
    common::run(&root, &["wait 2000", "context folder Scans", "context pick 2", "wait 1200", "state refused"], &[]);
    std::fs::set_permissions(&scans, std::fs::Permissions::from_mode(0o755)).unwrap();

    assert_eq!(notice(&root, "refused"), "The folder could not be made inside “Scans”: it cannot be written to.");
    assert!(!scans.join("New Folder").exists(), "nothing is made");
    common::run(&root, &["wait 2000", "context folder Scans", "context pick 2", "wait 1200", "keys escape", "wait 400", "state made"], &[]);
    assert!(scans.join("New Folder").is_dir(), "twin: the folder writable, it is made");
}
