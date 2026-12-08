//! A folder renamed from the navigator: a letter's case alone, a name another folder holds, and a
//! rename asked while a move runs.

use oni_app::app::Shell;
use oni_app::{Library, Navigator, Told};
use slint::{ComponentHandle, Model};
use std::path::Path;
use std::time::Duration;

use crate::common;
use crate::freshness::{disk, gpu, rig, row_titles, told};

pub(crate) fn rename(rig: &common::Rig, shell: &Shell, from: &str, to: &str) {
    let n = shell.window.global::<Navigator>();
    let at = |title: &str| row_titles(shell).iter().position(|t| t == title).unwrap_or_else(|| panic!("{title} not among {:?}", row_titles(shell)));
    assert!(n.invoke_row_menu(at(from) as i32));
    let lines = n.get_menu_lines();
    let item = (0..lines.row_count()).filter_map(|i| lines.row_data(i)).position(|l| l.text == "Rename…").expect("Rename… in the menu");
    n.invoke_menu_chosen(item as i32);
    rig.pump();
    n.invoke_rename_committed(at(from) as i32, to.into());
    rig.pump();
}

/// The folders in `folder` as the disk spells them.
pub(crate) fn on_disk(folder: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(folder).unwrap().flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    out.sort();
    out
}

pub(crate) fn a_rename_changing_only_case_renames_and_a_true_collision_is_refused() {
    let Some(gpu) = gpu("a rename") else { return };
    let d = disk("case", &["Home/Scans/roll 3/A.tif", "Home/Scans/Roll 5/B.tif"]);
    let rig = rig();
    let shell = d.launch(&gpu);
    // Scans in the library, so its rolls stand side by side under it.
    shell.add(&d.root.join("Home/Scans"));
    let ctl = shell.ctl.clone();
    rig.until("Scans read", Duration::from_secs(30), || ctl.state.borrow().read_done() && ctl.state.borrow().opened().is_some_and(|o| o.ends_with("Scans")));
    drop(ctl);
    shell.add(&d.root.join("Home/Scans/roll 3"));
    rig.until("Scans listed", Duration::from_secs(30), || row_titles(&shell).contains(&"roll 3".to_string()) && row_titles(&shell).contains(&"Roll 5".to_string()));

    // A letter's case alone: one folder, renamed, on a disk that ignores case too.
    rename(&rig, &shell, "roll 3", "Roll 3");
    rig.until("Roll 3 listed", Duration::from_secs(10), || row_titles(&shell).contains(&"Roll 3".to_string()));
    assert_eq!(on_disk(&d.root.join("Home/Scans")), ["Roll 3", "Roll 5"]);
    assert_eq!(told(&shell), "", "a case-only rename is no collision");

    // Twin: another folder's name is refused, both left as they were.
    rename(&rig, &shell, "Roll 3", "Roll 5");
    rig.until("the refusal said", Duration::from_secs(10), || !told(&shell).is_empty());
    assert_eq!(told(&shell), "The folder could not be renamed: an item of that name is already there");
    assert_eq!(on_disk(&d.root.join("Home/Scans")), ["Roll 3", "Roll 5"]);
    drop(shell);
    let _ = std::fs::remove_dir_all(&d.root);
}

pub(crate) fn a_rename_waits_for_a_move_under_way() {
    let Some(gpu) = gpu("a rename during a move") else { return };
    let d = disk("busy", &["Home/Scans/Roll 3/A.tif", "Home/Scans/Roll 3/B.tif"]);
    let rig = rig();
    let shell = d.launch(&gpu);
    let ctl = shell.ctl.clone();
    shell.add(&d.root.join("Home/Scans/Roll 3"));
    rig.until("Roll 3 read", Duration::from_secs(30), || ctl.state.borrow().read_done() && row_titles(&shell).contains(&"Roll 3".to_string()));
    rig.settle();
    shell.window.global::<Library>().invoke_tile_clicked(0, false, false);
    rig.pump();

    // Asked while the move to the ONI Trash runs, before anything lands: refused, said, nothing renamed.
    let n = shell.window.global::<Navigator>();
    let at = |title: &str| row_titles(&shell).iter().position(|t| t == title).unwrap() as i32;
    ctl.act(oni_app::Act::Remove);
    assert!(ctl.state.borrow().disk_busy(), "the move runs");
    assert!(n.invoke_row_menu(at("Roll 3")));
    let lines = n.get_menu_lines();
    let item = (0..lines.row_count()).filter_map(|i| lines.row_data(i)).position(|l| l.text == "Rename…").expect("Rename… in the menu");
    n.invoke_menu_chosen(item as i32);
    n.invoke_rename_committed(at("Roll 3"), "Portra".into());
    assert!(told(&shell).contains("is still under way"), "{}", told(&shell));
    rig.landed(&ctl);
    assert_eq!(on_disk(&d.root.join("Home/Scans")), ["Roll 3"]);
    shell.window.global::<Told>().invoke_closed();

    // Twin: the move landed, the same rename goes through.
    rename(&rig, &shell, "Roll 3", "Portra");
    rig.until("Portra on the disk", Duration::from_secs(10), || on_disk(&d.root.join("Home/Scans")) == ["Portra"]);
    assert_eq!(told(&shell), "");
    drop((ctl, shell));
    let _ = std::fs::remove_dir_all(&d.root);
}
