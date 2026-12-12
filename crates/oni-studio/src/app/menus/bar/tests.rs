use super::*;

fn names(menus: &[Menu]) -> Vec<String> {
    menus.iter().map(|m| m.name.to_string()).collect()
}

fn titled<'a>(menus: &'a [Menu], action: &dyn gpui::Action) -> Option<&'a str> {
    menus.iter().flat_map(|m| &m.items).find_map(|i| match i {
        MenuItem::Action { name, action: a, .. } if a.partial_eq(action) => Some(name.as_ref()),
        _ => None,
    })
}

#[test]
fn another_window_in_front_leaves_the_app_s_menu_alone() {
    let behind = Titles { front: false, ..Titles::default() };
    assert_eq!(names(&menus(&behind)), ["ONI"], "the log or the manual in front: the app's menu alone");
    let front = Titles { front: true, ..Titles::default() };
    assert!(menus(&front).len() > 1, "twin: the main window in front lays every menu: {:?}", names(&menus(&front)));
}

#[test]
fn paste_to_roll_counts_the_open_photo_and_the_photos_its_roll_reaches() {
    let laid = |reach| menus(&Titles { front: true, reach, ..Titles::default() });
    assert_eq!(titled(&laid(11), &PasteToRoll), Some("Paste to 12 Photos of the Roll"));
    assert_ne!(titled(&laid(11), &PasteToRoll), Some("Paste to 11 Photos of the Roll"), "twin: the open photo counts too");
    assert_eq!(titled(&laid(0), &PasteToRoll), Some("Paste to Roll"), "a roll reaching no other photo, or nothing copied");
}

/// Each line of the app's menu, a separator as "-": the system's own beside the studio's, in AppKit's order.
fn app_lines(menus: &[Menu]) -> Vec<String> {
    menus[0].items.iter().map(|i| match i {
        MenuItem::Action { name, .. } => name.to_string(),
        MenuItem::SystemMenu(m) => format!("[{}]", m.name),
        MenuItem::Submenu(m) => m.name.to_string(),
        MenuItem::Separator => "-".into(),
    }).collect()
}

#[test]
fn the_app_s_menu_holds_about_services_and_the_system_s_hiding() {
    let lines = app_lines(&menus(&Titles { front: true, ..Titles::default() }));
    let expected = ["About ONI", "-", "Settings…", "-", "[Services]", "-", "Hide ONI", "Hide Others", "Show All", "-", "Quit ONI"];
    assert_eq!(lines, expected);
    assert_eq!(app_lines(&menus(&Titles::default())), expected, "the same with another of the app's windows in front");
    assert!(titled(&menus(&Titles::default()), &HideOthers).is_some_and(|t| t != "Show All"), "twin: each line acts as it reads");
}

#[test]
fn ungroup_counts_the_photos_in_a_group_not_the_selection() {
    let laid = |count, members| menus(&Titles { front: true, count, members, ..Titles::default() });
    assert_eq!(titled(&laid(5, 3), &Ungroup), Some("Ungroup 3 Photos"), "three of the five selected stand in a group");
    assert_ne!(titled(&laid(5, 3), &Ungroup), Some("Ungroup 5 Photos"), "twin: the selection's count is not the group's");
    assert_eq!(titled(&laid(5, 1), &Ungroup), Some("Ungroup"), "one member is named bare");
}

#[test]
fn export_counts_what_it_reaches_not_the_selection() {
    let laid = |count, exports| menus(&Titles { front: true, count, exports, ..Titles::default() });
    assert_eq!(titled(&laid(0, 4), &Export), Some("Export 4 Photos…"), "nothing picked, a filter showing four");
    assert_ne!(titled(&laid(0, 4), &Export), Some("Export…"), "twin: the selection's none is not what Export reaches");
    assert_eq!(titled(&laid(3, 1), &Export), Some("Export…"), "one photo is named bare");
}

#[test]
fn the_bar_holds_no_line_2_0_5_never_had() {
    let laid = menus(&Titles { front: true, ..Titles::default() });
    for gone in [&SelectAll as &dyn gpui::Action, &History, &ToggleTrash, &RemoveFromProject, &DeleteProject] {
        assert_eq!(titled(&laid, gone), None, "{} stands in no menu", gone.name());
    }
    let submenus: Vec<&str> = laid.iter().flat_map(|m| &m.items).filter_map(|i| if let MenuItem::Submenu(m) = i { Some(m.name.as_ref()) } else { None }).collect();
    assert!(!submenus.contains(&"Add to Project"), "{submenus:?}");
    // Twin: the lines it had stand.
    for kept in [&Undo as &dyn gpui::Action, &Compare, &ToggleLibrary, &Reveal, &Remove] {
        assert!(titled(&laid, kept).is_some(), "{} stands", kept.name());
    }
}
