//! The flows on several photos and on the roll: two photos edited together, opening no tool, a photo trashed and back,
//! the roll named and its body typed in the Info column, kept for the next launch.

use crate::common::{self, Root, number};

fn exposure(photo: &std::path::Path) -> f64 {
    common::kept(photo, "lighting.exposure")
}

#[test]
fn two_photos_edited_together_both_take_the_move() {
    let root = Root::new("together");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = ["wait 2000", "select 0 1", "edit", "wait 3000", "state together", "set lighting.exposure 0.45", "wait 1500", "back", "wait 1500"];
    common::run(&root, &steps, &[]);

    assert_eq!(root.state("together")["together"], true, "the selection is edited together");
    assert!((exposure(&frames[0]) - 0.45).abs() < 1e-6, "the open photo takes the move");
    assert!((exposure(&frames[1]) - 0.45).abs() < 1e-6, "the other selected photo takes it too");
    assert!((exposure(&frames[2]) - 0.45).abs() > 1e-3, "twin: the photo left out keeps its own");
}

#[test]
fn while_writes_wait_no_frame_joins_the_sheet_said_and_the_selection_says_what_shows() {
    let root = Root::new("together-waits");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    // C's own exposure, which Paste to Roll rewrites from A's off the sheet, its read held 3 s and the drive let go then.
    let mut c = common::sidecar(&frames[2]);
    c.print.exposure = 0.5;
    oni_settings::sidecar::write(&c, &frames[2], oni_settings::sidecar::WriteOptions::default()).unwrap();
    let steps = [
        "wait 2000", "select 0", "edit", "until shown 6000", "copy", "select 0 1", "wait 1500", "state sheet", "slow-drive 3000", "keys cmd-alt-v", "wait 100",
        "slow-drive 0", "wait 200", "context library pick 3 cmd", "wait 300", "state picked", "keys cmd-a", "wait 300", "keys cmd-a", "wait 300",
        "state whole", "until written 40000", "wait 800", "keys cmd-a", "wait 1500", "state joined", "back", "wait 1000",
    ];
    common::run(&root, &steps, &[]);

    let sheet = root.state("sheet");
    let titles: Vec<_> = sheet["column"]["archive"]["rows"].as_array().into_iter().flatten().map(|r| r["title"].clone()).collect();
    assert_eq!(titles.get(3), Some(&serde_json::json!("C.tif")), "the archive's fourth row is C: {titles:?}\n{}", root.said());
    let (picked, whole, joined) = (root.state("picked"), root.state("whole"), root.state("joined"));
    let held = |s: &serde_json::Value| (s["together"].clone(), s["selected"].clone());
    assert_eq!(held(&picked), (true.into(), serde_json::json!([0, 1])), "⌘ on C joins nothing while B is written: {}", root.said());
    assert_eq!(picked["notice_title"], "Sheet", "said under the sheet's name");
    assert_eq!(held(&whole), (false.into(), serde_json::json!([0])), "⌘A left the sheet, then joined nothing: {}", root.said());
    // Twin: once the writes end, the same key shows every frame together and the selection holds them.
    assert_eq!(held(&joined), (true.into(), serde_json::json!([0, 1, 2])), "{}", root.said());
    assert_eq!(common::sidecar(&frames[2]).print.exposure, 0.0, "the paste reached C off the sheet");
}

#[test]
fn a_photo_goes_to_the_oni_trash_and_comes_back() {
    let root = Root::new("trash");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000",
        "select 1",
        "keys cmd-backspace",
        "wait 800",
        "state removed",
        "menu ToggleTrash",
        "wait 600",
        "state trash",
        "select 1",
        "keys cmd-shift-backspace",
        "wait 800",
        "menu ToggleTrash",
        "wait 600",
        "state restored",
    ];
    common::run(&root, &steps, &[]);

    let removed = root.state("removed");
    assert_eq!(removed["shown_photos"], serde_json::json!(["A.tif", "C.tif"]), "B leaves the gallery: {}", removed["shown_photos"]);
    assert!(frames[1].exists(), "its original stays where it is");
    let trash = root.state("trash");
    assert_eq!((trash["trash_open"].clone(), trash["shown_photos"].clone()), (true.into(), serde_json::json!(["B.tif"])), "the trash shows B alone");
    let restored = root.state("restored");
    assert_eq!(restored["shown_photos"], serde_json::json!(["A.tif", "B.tif", "C.tif"]), "Restore puts B back");
    assert!(common::loaded(&frames[1]).trashed_at.is_none(), "its sidecar no longer marks it");
}

#[test]
fn the_roll_is_named_and_its_body_kept() {
    let root = Root::new("info");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = ["wait 2000", "select 0", "state before", "info name Summer", "wait 400", "info body Nikon FM2", "wait 800", "state typed"];
    common::run(&root, &steps, &[]);
    common::run(&root, &["wait 2000", "select 1", "state again"], &[]);

    assert_ne!(root.state("before")["roll"]["name"], "Summer", "twin: the roll has another name at first");
    let typed = root.state("typed");
    assert_eq!((typed["roll"]["name"].clone(), typed["roll"]["body"].clone()), ("Summer".into(), "Nikon FM2".into()), "{}", typed["roll"]);
    let again = root.state("again");
    assert_eq!((again["roll"]["name"].clone(), again["roll"]["body"].clone()), ("Summer".into(), "Nikon FM2".into()), "kept for the next launch: {}", again["roll"]);
}

#[test]
fn the_body_typed_in_info_is_written_in_the_export() {
    let root = Root::new("info-export");
    common::roll(&root, &["A.tif", "B.tif"]);
    let (with, without) = (root.scans().parent().unwrap().join("With.jpg"), root.scans().parent().unwrap().join("Without.jpg"));
    let (first, second) = (format!("export {}", without.display()), format!("export {}", with.display()));
    let steps = ["wait 2000", "select 0", &first, "wait 300", "until exported 30000", "info body Nikon FM2", "wait 800", &second, "wait 300", "until exported 30000"];
    common::run(&root, &steps, &[]);

    let holds = |file: &std::path::Path| std::fs::read(file).unwrap_or_else(|e| panic!("{}: {e}\n{}", file.display(), root.said())).windows(9).any(|w| w == b"Nikon FM2");
    assert!(holds(&with), "the export names the roll's body in its EXIF");
    assert!(!holds(&without), "twin: the export before it was typed names none");
}

#[test]
fn an_export_carries_the_display_p3_profile_it_was_edited_in() {
    let root = Root::new("export-icc");
    common::roll(&root, &["A.tif"]);
    let out = root.scans().parent().unwrap().join("A.jpg");
    let steps = ["wait 2000".to_string(), "select 0".into(), format!("export {}", out.display()), "wait 300".into(), "until exported 30000".into()];
    common::run(&root, &steps.iter().map(String::as_str).collect::<Vec<_>>(), &[]);

    let bytes = std::fs::read(&out).unwrap();
    let holds = |needle: &[u8]| bytes.windows(needle.len()).any(|w| w == needle);
    let wide: Vec<u8> = "Display P3".encode_utf16().flat_map(u16::to_be_bytes).collect();
    assert!(holds(b"ICC_PROFILE\0"), "the JPEG carries an ICC profile");
    assert!(holds(b"Display P3") || holds(&wide), "the profile is Display P3, the space the canvas is proofed in");
    assert!(!holds(b"sRGB IEC61966"), "twin: not the sRGB profile");
}

#[test]
fn the_roll_s_marker_is_read_once_then_kept_as_written_and_again_on_refresh() {
    let root = Root::new("info-marker");
    common::roll(&root, &["A.tif", "B.tif"]);
    let (scans, flag) = (root.scans(), root.state_file("redone"));
    // Another app names the roll once the studio has written Summer, as a sync could.
    let watcher = {
        let (scans, flag) = (scans.clone(), flag.clone());
        std::thread::spawn(move || {
            for _ in 0..400 {
                if flag.exists() {
                    let mut film = oni_library::folders::roll(&scans.to_string_lossy()).expect("the marker Summer wrote");
                    film.name = "Winter".into();
                    return oni_library::folders::set_roll(Some(&film), &scans.to_string_lossy()).is_ok();
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            false
        })
    };
    let steps = [
        "wait 2000", "select 0", "info name Summer", "wait 400", "keys cmd-z", "wait 400", "state undone", "keys shift-cmd-z", "wait 400",
        "state redone", "wait 800", "state kept", "keys cmd-r", "wait 800", "state refreshed",
    ];
    common::run(&root, &steps, &[]);
    assert!(watcher.join().unwrap(), "the marker renamed behind the studio");

    let name = |s: &str| root.state(s)["roll"]["name"].as_str().unwrap_or_default().to_string();
    assert_ne!(name("undone"), "Summer", "⌘Z takes the name back off the marker");
    assert_eq!(name("redone"), "Summer", "⇧⌘Z lays it again");
    assert_eq!(name("kept"), "Summer", "the column reads the marker it wrote, not the disk on every frame");
    assert_eq!(name("refreshed"), "Winter", "twin: ⌘R reads the disk again and finds the name another app wrote");
}

#[test]
fn reset_settings_on_the_photos_picked_is_one_step() {
    let root = Root::new("reset-picked");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let pasted = ["wait 2000", "edit", "until shown 4000", "set lighting.exposure 0.6", "wait 600", "copy", "back", "wait 800", "select 1 2", "paste", "wait 800"];
    let reset_undone: Vec<&str> = pasted.into_iter().chain(["keys cmd-shift-r", "wait 800", "keys cmd-z", "wait 800"]).collect();
    common::run(&root, &reset_undone, &[]);
    assert!(frames.iter().all(|f| (exposure(f) - 0.6).abs() < 1e-6), "one ⌘Z takes the reset off both photos at once");

    common::run(&root, &["wait 2000", "select 1 2", "keys cmd-shift-r", "wait 800"], &[]);
    assert!(frames[1..].iter().all(|f| exposure(f).abs() < 1e-6), "twin: ⇧⌘R in the gallery resets both photos picked");
    assert!((exposure(&frames[0]) - 0.6).abs() < 1e-6, "the photo left out keeps its own");
}

#[test]
fn frames_together_open_no_crop_nor_de_dust_and_take_no_mirror() {
    let root = Root::new("together-tools");
    let frames = common::roll(&root, &["A.tif", "B.tif"]);
    let steps = ["wait 2000", "select 0 1", "edit", "wait 3000", "keys cmd-k", "wait 300", "state cropped", "tab dedust", "wait 300", "state dusted"];
    let alone = ["back", "wait 1500", "select 1", "edit", "until shown 4000", "keys cmd-k", "wait 300", "state alone", "keys cmd-shift-m", "wait 800"];
    let steps: Vec<&str> = steps.into_iter().chain(["keys cmd-shift-m", "wait 800"]).chain(alone).collect();
    common::run(&root, &steps, &[]);

    assert_eq!(root.state("cropped")["together"], true, "the frames are together");
    assert_ne!(root.state("cropped")["tab"], "Crop", "⌘K opens no crop on frames together");
    assert_ne!(root.state("dusted")["tab"], "Dedust", "nor De-dust");
    assert!(!common::sidecar(&frames[0]).geometry.mirrored, "Mirror lays on none of them");
    assert_eq!(root.state("alone")["tab"], "Crop", "twin: one photo opens its crop");
    assert!(common::sidecar(&frames[1]).geometry.mirrored, "twin: and takes Mirror");
}

#[test]
fn frames_together_read_their_span_and_a_move_shifts_each_by_the_hand_s_distance() {
    let root = Root::new("together-spans");
    let frames = common::roll(&root, &["A.tif", "B.tif"]);
    let one = |i: &str, v: &str| ["back".to_string(), "wait 1000".into(), format!("select {i}"), "edit".into(), "until shown 4000".into(), format!("set lighting.exposure {v}"), "wait 800".into()];
    let mut steps: Vec<String> = vec!["wait 2000".into()];
    steps.extend(one("0", "0.2"));
    steps.extend(one("1", "0.5"));
    steps.extend(["back", "wait 1000", "select 0 1", "edit", "wait 3000", "state apart", "set lighting.exposure 0.6", "wait 1500", "state moved", "back", "wait 1500"].map(String::from));
    common::run(&root, &steps.iter().map(String::as_str).collect::<Vec<_>>(), &[]);

    let apart = root.state("apart");
    let span = apart["spans"]["lighting.exposure"].as_array().map(|s| number(&s[1]) - number(&s[0]));
    assert!(span.is_some_and(|s| (s - 0.3).abs() < 1e-3), "Exposure reads the frames' span, 0.3 wide: {}", apart["spans"]);
    assert!(apart["spans"].get("lighting.contrast").is_none(), "twin: a slider every frame agrees on reads one value");
    let open = number(&apart["values"]["lighting.exposure"]);
    let (a, b) = (common::kept(&frames[0], "lighting.exposure"), common::kept(&frames[1], "lighting.exposure"));
    let by = 0.6 - open;
    assert!((a - (0.2 + by)).abs() < 1e-3 && (b - (0.5 + by)).abs() < 1e-3, "each moved by the hand's {by}: {a} {b}");
    assert!((a - b).abs() > 0.2, "twin: neither took the other's value");
}

#[test]
fn a_date_typed_on_a_folder_never_named_makes_its_marker_one_step_and_undo_takes_it_away() {
    let root = Root::new("roll-date");
    common::roll(&root, &["A.tif", "B.tif"]);
    let scans = root.scans();
    let listed = || {
        let mut names: Vec<String> = std::fs::read_dir(&scans).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    };
    let marker = || oni_library::folders::roll(&scans.to_string_lossy());
    assert!(marker().is_none(), "the folder holds no marker yet");
    let before = listed();
    let flag = root.state_file("typed");
    let seen = {
        let (scans, flag) = (scans.clone(), flag.clone());
        std::thread::spawn(move || {
            for _ in 0..400 {
                if flag.exists() {
                    return oni_library::folders::roll(&scans.to_string_lossy());
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            None
        })
    };
    common::run(&root, &["wait 2000", "select 0", "info year 2024", "wait 600", "state typed", "wait 300", "keys cmd-z", "wait 600", "state undone"], &[]);

    let written = seen.join().unwrap().expect("the year typed wrote the folder's marker");
    assert_eq!(written.shot_date.map(|d| oni_library::info::ymd(d).0), Some(2024), "{written:?}");
    assert_eq!(written.name, scans.file_name().unwrap().to_string_lossy(), "named after its folder");
    assert!(marker().is_none(), "twin: one ⌘Z takes the marker away whole");
    assert_eq!(listed(), before, "no photo moved");
}

#[test]
fn clear_shot_date_dates_the_roll_by_its_photos_again() {
    let root = Root::new("clear-date");
    common::roll(&root, &["A.tif", "B.tif"]);
    let scans = root.scans();
    let steps = ["wait 2000", "select 0", "info year 2024", "wait 600", "state typed", "click info-date-clear 0.5 0.5", "wait 600", "state cleared"];
    common::run(&root, &steps, &[]);
    let marker = || oni_library::folders::roll(&scans.to_string_lossy());
    assert_eq!(root.state("typed")["roll"]["year"], 2024, "twin: the roll was dated before");
    assert!(root.state("cleared")["roll"]["year"].is_null(), "the column shows it undated");
    assert!(marker().is_some_and(|f| f.shot_date.is_none()), "Clear Shot Date takes the roll's date away: {:?}\n{}", marker(), root.said());
    assert_eq!(marker().map(|f| f.name), Some(scans.file_name().unwrap().to_string_lossy().into_owned()), "twin: the rest of the roll is kept");
}

#[test]
fn the_whole_roll_together_ends_when_another_roll_opens() {
    let root = Root::new("whole-roll");
    let first = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    // A second roll whose frames share the first's names, as two scans of one camera's counter do.
    let other = root.support().with_file_name("Roll8");
    let second: Vec<_> = ["A.tif", "B.tif", "C.tif"].iter().map(|n| other.join(n)).collect();
    std::fs::create_dir_all(&other).unwrap();
    for (i, f) in second.iter().enumerate() {
        oni_fixtures::tiff::linear_tiff(f, 96, 64, 1.0 - 0.2 * i as f32);
    }
    common::prepared(&second);
    let folder = format!("folder {}", other.display());
    let steps = [
        "wait 2000", "edit", "until shown 6000", "hover sheet 0.5 0.5", "wait 1200", "state one", "keys cmd-a", "wait 500", "state together",
        "set lighting.exposure 0.5", "wait 1500", "hover sheet 0.5 0.5", "wait 1200", "state sheet", "keys cmd-a", "wait 500", "state alone",
        &folder, "wait 2000", "state opened", "edit", "until shown 6000", "set lighting.exposure 0.5", "wait 1500", "back", "wait 1000",
    ];
    common::run(&root, &steps, &[]);

    let exposure = |p: &std::path::Path| common::sidecar(p).print.exposure;
    assert_eq!(root.state("together")["together"], true, "the whole roll shown together");
    assert_eq!(root.state("sheet")["tip"], "Back to One Photo", "the sheet's key says how to leave it");
    // Twin: one photo open, the key offers the whole roll, and pressed again it leaves the sheet.
    assert_eq!(root.state("one")["tip"], "Show the Whole Roll Together (⌘A)");
    assert_eq!(root.state("alone")["together"], false, "⌘A again shows the open photo alone");
    // Twin: together, the step reached every frame of the roll.
    assert!(first.iter().all(|f| exposure(f) != 0.0), "the step reached the frames together");
    assert_eq!(root.state("opened")["together"], false, "another roll opened ends the group");
    assert_ne!(exposure(&second[0]), 0.0, "the step moved the open frame");
    assert!(second[1..].iter().all(|f| exposure(f) == 0.0), "and it alone: the other roll's B and C stay at rest");
}
