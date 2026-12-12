use super::*;
use crate::scratch::Scratch;

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

fn at(paths: &[&str]) -> Places {
    Places { version: VERSION, places: paths.iter().map(|p| Place::at(p)).collect() }
}

#[test]
fn a_folder_opened_lies_under_the_one_holding_it_or_takes_those_it_holds_and_follows_a_rename() {
    let seeded = Places::seeded(&Roots { version: 1, paths: strings(&["/a", "/b/c"]), active: Some("/b/c".into()) });
    assert_eq!(seeded.paths(), ["/a", "/b/c"]);
    let mut library = at(&["/a/b", "/c"]);
    assert!(!library.admit("/a/b/roll"), "a folder under one kept is never listed twice");
    assert!(library.admit("/a"));
    assert_eq!(library.paths(), ["/c", "/a"], "the folder holding one takes its place");
    assert!(library.remove("/a").is_some() && library.remove("/a").is_none());
    assert_eq!(library.paths(), ["/c"]);
    // Twin: a folder beside one, sharing the start of its name, holds nothing of it.
    assert!(library.admit("/cd"));
    assert_eq!(library.paths(), ["/c", "/cd"]);
    assert_eq!(at(&["/b", "/a z", "/A"]).by_name(), ["/A", "/a z", "/b"]);
    let mut moved = at(&["/r/trip", "/r/trip/day2", "/r/tripod"]);
    moved.places[0].file_id = Some(7);
    moved.follow("/r/trip", "/s/trip");
    assert_eq!(moved.paths(), ["/s/trip", "/r/tripod"], "a folder moved under another of the list shows under it");
    let first = &moved.places[0];
    assert_eq!((&first.volume, first.file_id), (&None, None), "where it was says nothing of where it is");
    // Followed onto a folder already there: kept once, where the earlier one stood.
    let mut both = at(&["/x/new", "/r/old", "/r/old/in"]);
    both.follow("/r/old", "/x/new");
    assert_eq!(both.paths(), ["/x/new"]);
    // Moved under a folder of the list, a folder leaves its own row; twin: moved beside it, it keeps one.
    let mut under = at(&["/t7/scans", "/old/roll 1"]);
    under.follow("/old/roll 1", "/t7/scans/roll 1");
    assert_eq!(under.paths(), ["/t7/scans"]);
    let mut beside = at(&["/t7/scans", "/old/roll 1"]);
    beside.follow("/old/roll 1", "/t7/roll 1");
    assert_eq!(beside.paths(), ["/t7/scans", "/t7/roll 1"]);
}

#[test]
fn forgetting_a_folder_takes_its_favourites_and_those_inside_alone() {
    let mut favourites = at(&["/r/trip", "/r/trip/day2", "/r/tripod", "/s"]);
    assert_eq!(favourites.forget("/r/trip"), 2);
    assert_eq!(favourites.paths(), ["/r/tripod", "/s"]);
    // Twin: a folder holding no favourite takes none, a sibling named alike neither.
    assert_eq!(favourites.forget("/r/tri"), 0);
    assert_eq!(favourites.paths(), ["/r/tripod", "/s"]);
}

#[test]
fn the_file_is_indented_json_under_state() {
    let scratch = Scratch::new("places");
    assert_eq!(Places::load(scratch.path()), None);
    let mut favourites = at(&["/Users/a/Scans"]);
    favourites.places[0].file_id = Some(42);
    favourites.save(scratch.path()).unwrap();
    let text = std::fs::read_to_string(scratch.path().join("State/library.json")).unwrap();
    assert_eq!(text, "{\n  \"version\": 1,\n  \"places\": [\n    {\n      \"path\": \"/Users/a/Scans\",\n      \"fileId\": 42\n    }\n  ]\n}\n");
    assert_eq!(Places::load(scratch.path()), Some(favourites));
}

/// The Finder renames `roll 8` to `Roll 8`: the library keeps its row and its photos stay inside it.
#[cfg(any(target_os = "macos", windows))]
#[test]
fn a_case_only_rename_outside_oni_keeps_the_library_s_folder() {
    let scratch = Scratch::new("case");
    let root = crate::paths::normal(&scratch.path().to_string_lossy()).into_owned();
    assert!(crate::paths::ignores_case(&root), "the check runs on a volume blind to case");
    std::fs::create_dir_all(scratch.path().join("roll 8")).unwrap();
    std::fs::write(scratch.path().join("roll 8").join("a.NEF"), [0u8]).unwrap();
    let starred = crate::navigator::children(&root).unwrap().remove(0);
    let mut stars = Places::default();
    assert!(stars.admit(&starred));
    stars.save(scratch.path()).unwrap();
    std::fs::rename(scratch.path().join("roll 8"), scratch.path().join("Roll 8")).unwrap();
    let row = crate::navigator::children(&root).unwrap().remove(0);
    assert!(row.ends_with("/Roll 8"), "the disk lists the new case");
    let image = crate::paths::canonical(&scratch.path().join("Roll 8").join("a.NEF"));
    let survey = crate::roots::survey(std::slice::from_ref(&row), &|| true);
    for loaded in [stars.clone(), Places::load(scratch.path()).unwrap()] {
        assert!(loaded.contains(&row), "the library keeps the renamed row");
        assert!(survey.images.iter().all(|i| loaded.places.iter().any(|p| holds(&p.path, i))) && survey.images == [image.clone()]);
    }
    assert!(stars.remove(&row).is_some());
    assert!(stars.places.is_empty(), "removing the row takes the old spelling with it");
    // Twin: compared byte for byte, the favourite names neither the row nor the photo.
    assert!(starred != row && !image.starts_with(&format!("{starred}/")));
}

#[test]
fn a_place_removed_comes_back_with_its_identity_unless_the_list_holds_it() {
    let mut library = at(&["/a", "/c"]);
    library.places[0].file_id = Some(7);
    let removed = library.remove("/a").unwrap();
    assert!(library.put_back(removed.clone()));
    assert_eq!((library.paths(), library.places[1].file_id), (strings(&["/c", "/a"]), Some(7)), "back with its identity");
    assert!(!library.put_back(removed), "twin: a place the list holds is not put back twice");
    assert_eq!(library.paths(), ["/c", "/a"]);
}
