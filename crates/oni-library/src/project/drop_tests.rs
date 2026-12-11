//! A drop in a project lands where its line shows, in the project's own order whatever roll each photo lies in, and
//! writes that order back, one step of the history; a project dropped among the others takes a place and no step.

use super::*;
use crate::history::{History, Members};
use crate::index::Entry;
use std::collections::HashSet;

fn stamp() -> Date {
    Date::since_reference_date(8e8)
}

fn of(path: &str) -> Member {
    Member::new(Some(path), Some(&format!("f{path}")))
}

fn members(paths: &[&str]) -> Vec<Member> {
    paths.iter().map(|p| of(p)).collect()
}

fn rows(paths: &[&str]) -> Vec<Entry> {
    paths.iter().map(|p| Entry::new(p, stamp(), &format!("f{p}"))).collect()
}

fn picked(paths: &[&str]) -> HashSet<String> {
    paths.iter().map(|s| s.to_string()).collect()
}

/// The project's photos as it shows them.
fn shown(projects: &[Project], id: Id, library: &[Entry]) -> Vec<String> {
    let group = grouped(projects, &Reach::rows(library)).into_iter().find(|g| g.id == id).unwrap();
    group.entries.into_iter().map(|e| e.path).collect()
}

const R10: [&str; 3] = ["/s/Roll 10/A", "/s/Roll 10/C", "/s/Roll 10/D"];
const R8: [&str; 2] = ["/s/Roll 8/A", "/s/Roll 8/B"];

/// Stored A C, a member no row shows, Roll 8's A B, then D, shown so. A dragged past D lands last,
/// the order shown written back, the unseen member kept at its index.
#[test]
fn a_drop_lands_where_its_line_shows_and_writes_the_order_shown() {
    let library = rows(&[R10[0], R10[1], R10[2], R8[0], R8[1], "/s/Roll 10/X"]);
    let unseen = Member::new(None, Some("1-unseen"));
    let client = Project::new("Client", stamp(), vec![of(R10[0]), of(R10[1]), unseen.clone(), of(R8[0]), of(R8[1]), of(R10[2])]);
    let other = Project::new("Other", Date::since_reference_date(9e8), vec![of("/s/Roll 10/X")]);
    let (id, other_id) = (client.id, other.id);
    let mut projects = vec![client, other];
    assert_eq!(shown(&projects, id, &library), [R10[0], R10[1], R8[0], R8[1], R10[2]], "the stored order, rolls interleaved");
    assert!(reorder_drop(&mut projects, &Reach::rows(&library), &picked(&[R10[0]]), R10[2], true));
    assert_eq!(shown(&projects, id, &library), [R10[1], R8[0], R8[1], R10[2], R10[0]]);
    assert_eq!(projects[0].members, [of(R10[1]), of(R8[0]), unseen, of(R8[1]), of(R10[2]), of(R10[0])]);
    // A photo of Roll 8 lands beside one of Roll 10: no roll keeps a photo apart.
    assert!(reorder_drop(&mut projects, &Reach::rows(&library), &picked(&[R8[1]]), R10[1], false));
    assert_eq!(shown(&projects, id, &library), [R8[1], R10[1], R8[0], R10[2], R10[0]]);
    // Twin: dropped where it already stands, nothing changes.
    let before = projects.clone();
    assert!(!reorder_drop(&mut projects, &Reach::rows(&library), &picked(&[R8[1]]), R10[1], false));
    assert_eq!(projects, before);
    assert!(reorder_drop(&mut projects, &Reach::rows(&library), &picked(&["/s/Roll 10/X"]), R10[0], true));
    assert_eq!(shown(&projects, id, &library).last().map(String::as_str), Some("/s/Roll 10/X"));
    assert!(projects.iter().find(|p| p.id == other_id).unwrap().members.is_empty(), "X left Other, as the line was Client's");
}

#[test]
fn a_drop_lands_before_its_target_members_first_then_the_joining_ones() {
    let library = rows(&["/r/a", "/r/b", "/r/c", "/r/d", "/r/x"]);
    let reach = Reach::rows(&library);
    let trip = Project::new("Trip", stamp(), members(&["/r/a", "/r/b", "/r/c", "/r/d"]));
    let other = Project::new("Other", stamp(), members(&["/r/x"]));
    let trip_id = trip.id;
    let mut projects = vec![other, trip];
    // d and x dragged before b: d already a member moves first, x joins after it and leaves Other.
    assert!(reorder_drop(&mut projects, &reach, &picked(&["/r/x", "/r/d"]), "/r/b", false));
    assert!(projects[0].name == "Other" && projects[0].members.is_empty(), "Other held only x and stays, empty");
    assert_eq!(projects[1].id, trip_id);
    assert_eq!(projects[1].members, members(&["/r/a", "/r/d", "/r/x", "/r/b", "/r/c"]));
    // Twin: the target dragged onto itself moves nothing.
    assert!(!reorder_drop(&mut projects, &reach, &picked(&["/r/b"]), "/r/b", false));
    // A drop on a photo in no project lands nowhere.
    assert!(!reorder_drop(&mut projects, &reach, &picked(&["/r/a"]), "/r/loose", false));
}

/// a dragged from P to Q, then Q deleted by hand: the drag's redo leaves a in P, never in no project.
#[test]
fn a_redo_toward_a_project_deleted_since_leaves_the_photo_where_it_stands() {
    let library = rows(&["/r/a", "/r/b", "/r/c"]);
    let reach = Reach::rows(&library);
    let (p, q) = (Project::new("P", stamp(), members(&["/r/a", "/r/b"])), Project::new("Q", stamp(), members(&["/r/c"])));
    let (p_id, q_id) = (p.id, q.id);
    let mut projects = vec![p, q];
    let before = rosters(&projects);
    assert!(reorder_drop(&mut projects, &reach, &picked(&["/r/a"]), "/r/c", false));
    let after = rosters(&projects);
    regroup(&mut projects, &after, &before);
    assert_eq!(projects.iter().find(|p| p.id == p_id).unwrap().members, members(&["/r/a", "/r/b"]), "the undo gives a back to P");
    delete(&mut projects, q_id);
    regroup(&mut projects, &before, &after);
    assert_eq!(projects.iter().find(|p| p.id == p_id).unwrap().members, members(&["/r/a", "/r/b"]), "a stays in P");
    // Twin: P's end laid alone takes a out of every project.
    assert!(!after[&p_id].members.contains(&of("/r/a")));
}

#[test]
fn a_project_dragged_among_its_siblings_takes_an_order_between_the_target_and_the_one_above() {
    let old = Project::new("Old", Date::since_reference_date(0.0), vec![]);
    let mid = Project::new("Mid", Date::since_reference_date(100.0), vec![]);
    let new = Project::new("New", Date::since_reference_date(200.0), vec![]);
    let (old_id, mid_id, new_id) = (old.id, mid.id, new.id);
    let mut projects = vec![old, mid, new];
    let order = |p: &[Project]| -> Vec<String> { grouped(p, &Reach::rows(&[])).into_iter().map(|g| g.project.name).collect() };
    assert_eq!(order(&projects), ["New", "Mid", "Old"]);
    assert!(reorder_root(&mut projects, &HashSet::from([old_id]), mid_id));
    assert_eq!(order(&projects), ["New", "Old", "Mid"], "dropped before Mid, it shows above it");
    assert_eq!(projects[0].manual_order, Some(150.0));
    assert_eq!((projects[1].manual_order, projects[2].manual_order), (None, None), "only the project dragged takes a place");
    // Before the head, a day above it frames the step.
    assert!(reorder_root(&mut projects, &HashSet::from([mid_id]), new_id));
    assert_eq!(order(&projects), ["Mid", "New", "Old"]);
    assert_eq!(projects[1].manual_order, Some(200.0 + 86_400.0 / 2.0));
    // Twins: the target alone dragged onto itself is refused, and one dropped just above where it stands writes nothing.
    assert!(!reorder_root(&mut projects, &HashSet::from([new_id]), new_id));
    let before = projects.clone();
    assert!(!reorder_root(&mut projects, &HashSet::from([mid_id]), new_id));
    assert_eq!(projects, before);
}

/// A member moved is one step the Undo key takes back; a project's place is none, as its name is none.
#[test]
fn a_member_moved_is_a_step_and_a_project_s_place_is_none() {
    let library = rows(&["/r/a", "/r/b"]);
    let reach = Reach::rows(&library);
    let mut projects = vec![Project::new("Old", Date::since_reference_date(0.0), members(&["/r/a", "/r/b"]))];
    projects.push(Project::new("New", stamp(), Vec::new()));
    let (old, new) = (projects[0].id, projects[1].id);
    let mut h = History::default();
    let before = rosters(&projects);
    assert!(reorder_root(&mut projects, &HashSet::from([old]), new));
    h.record_members(Members { before: before.clone(), after: rosters(&projects) }, "Move");
    assert!(!h.can_undo(), "a place opens no step");
    // Twin: compared whole, the projects did change.
    assert_ne!(before, rosters(&projects));
    let before = rosters(&projects);
    assert!(reorder_drop(&mut projects, &reach, &picked(&["/r/b"]), "/r/a", false));
    h.record_members(Members { before, after: rosters(&projects) }, "Move");
    assert_eq!(h.undo_label(), Some("Move"), "a member moved opens one");
}
