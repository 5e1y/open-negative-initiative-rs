use super::*;
use crate::scratch::Scratch;
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::time::{Duration, Instant};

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
fn a_folder_put_back_keeps_its_disk_and_file_id() {
    let mut library = at(&["/t7/scans", "/home/roll 8"]);
    library.places[0].file_id = Some(9);
    let removed = library.remove("/t7/scans").unwrap();
    assert!(library.put_back(removed));
    assert_eq!(library.places.last().map(|p| (p.path.as_str(), p.file_id)), Some(("/t7/scans", Some(9))));
    // Twin: admitted by its path alone, it would come back knowing nothing of itself.
    let mut bare = at(&["/home/roll 8"]);
    assert!(bare.admit("/t7/scans"));
    assert_eq!(bare.places.last().and_then(|p| p.file_id), None);
    assert!(!library.put_back(Place::at("/t7/scans/roll 2")), "put back under a folder listed, it stays under it");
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

/// A starred folder on a NAS asleep: its read hangs in the disk, and every other folder lands all
/// the same, on the very pool the navigator lists its rows with.
#[test]
fn a_stuck_favourite_does_not_block_the_others() {
    let run = |stuck: Duration, patience: Duration| {
        let release = Arc::new((Mutex::new(false), Condvar::new()));
        let (send, landed) = mpsc::channel::<String>();
        let held = release.clone();
        let folders = strings(&["/Volumes/NAS/Scans", "/a", "/b", "/c"]);
        read_apart(
            folders,
            1,
            stuck,
            move |folder| {
                if folder.starts_with("/Volumes/NAS") {
                    let (lock, wake) = &*held;
                    let mut free = lock.lock().unwrap();
                    while !*free {
                        free = wake.wait(free).unwrap();
                    }
                }
                folder.len()
            },
            move |batch| batch.into_iter().for_each(|(f, _)| {
                let _ = send.send(f);
            }),
        );
        let began = Instant::now();
        let mut got = Vec::new();
        while got.len() < 3 && began.elapsed() < patience {
            if let Ok(f) = landed.recv_timeout(Duration::from_millis(20)) {
                got.push(f);
            }
        }
        let (lock, wake) = &*release;
        *lock.lock().unwrap() = true;
        wake.notify_all();
        got
    };
    assert_eq!(run(STUCK, Duration::from_secs(5)), ["/a", "/b", "/c"], "the others land while the NAS sleeps");
    // Twin: a pool that waits for every read it started holds the others behind the stuck one.
    assert!(run(Duration::from_secs(3600), Duration::from_millis(600)).is_empty());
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
