use super::*;
use crate::roll::tests::roll;
use std::path::PathBuf;

/// A scan of two pictures of a colour negative side by side in their holder, four pixels a millimetre tenth, a sixth of it
/// bare film between them.
fn halves(at: &Path) {
    image::RgbImage::from_fn(800, 560, |x, y| {
        if x.min(y).min(799 - x).min(559 - y) < 16 {
            return image::Rgb([2, 2, 2]);
        }
        let picture = (60..500).contains(&y) && ((40..380).contains(&x) || (420..760).contains(&x));
        let d = if picture { 40 + (x * 7 % 90 + y / 6) / 3 } else { 0 };
        image::Rgb([(222 - d) as u8, (158 - d) as u8, (112 - d) as u8])
    })
    .save(at)
    .unwrap();
}

fn text(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

#[test]
fn a_roll_of_scans_of_two_stands_as_its_pictures_and_goes_back() {
    let Some((root, core)) = roll("strips", 0, None) else { return crate::skipped("SKIPPED a roll's strips: no device") };
    let folder = root.join("roll");
    let scans: Vec<PathBuf> = ["A", "B"].iter().map(|n| folder.join(format!("{n}.png"))).collect();
    scans.iter().for_each(|s| halves(s));
    let bytes = std::fs::read(&scans[0]).unwrap();
    core.open_roll(text(&folder)).unwrap();
    let found = strips_among(core.photo_paths());
    assert_eq!(found.iter().map(|s| (s.scan.clone(), s.frames.len())).collect::<Vec<_>>(), [(text(&scans[0]), 2), (text(&scans[1]), 2)]);
    assert!((found[0].frames[1].x - 0.525).abs() < 0.01 && (found[0].frames[1].width - 0.425).abs() < 0.01, "{:?}", found[0].frames);
    assert!(folder.read_dir().unwrap().count() == 2, "twin: finding them writes nothing");
    core.cut_strips(text(&folder), found.clone()).unwrap();
    let cut = core.open_roll(text(&folder)).unwrap();
    assert_eq!(cut.photos, ["A-1.oniframe", "A-2.oniframe", "B-1.oniframe", "B-2.oniframe"], "a photo a picture, the scans out of the way");
    assert!(strips_among(core.photo_paths()).is_empty(), "none is asked again");
    let size = core.frame_sizes()[1].expect("its size");
    assert!((size.width - 340.0).abs() < 6.0 && (size.height - 440.0).abs() < 6.0, "{size:?}");
    let tile = core.thumbnail(1, 400).expect("its tile");
    assert!(tile.width < tile.height, "its own picture, never the scan's");
    assert_eq!(strip_of(text(&folder), core.photo_paths()[3].clone()).unwrap(), found[1], "read back to be moved");
    // Kept whole, a scan stands as it did.
    core.cut_strips(text(&folder), vec![Strip { frames: Vec::new(), ..found[0].clone() }]).unwrap();
    assert_eq!(core.open_roll(text(&folder)).unwrap().photos, ["A.png", "B-1.oniframe", "B-2.oniframe"]);
    assert_eq!(std::fs::read(&scans[0]).unwrap(), bytes, "no scan is ever written");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn each_picture_of_a_cut_roll_is_prepared_and_edited_on_its_own() {
    let Some((root, core)) = roll("strips-prepared", 0, None) else { return crate::skipped("SKIPPED a cut roll prepared: no device") };
    let folder = root.join("roll");
    halves(&folder.join("A.png"));
    let found = strips_among(vec![text(&folder.join("A.png"))]);
    core.cut_strips(text(&folder), found).unwrap();
    core.open_roll(text(&folder)).unwrap();
    let film = crate::Film::Colour;
    core.prepare(film, core.default_stock(film).unwrap(), Window { x: 0.1, y: 0.1, width: 0.8, height: 0.8 }).unwrap();
    core.ask_photo(0);
    core.open_photo(0).unwrap();
    core.rotate(1).unwrap();
    core.lock().store.flush();
    let turns = |i: u32| crate::roll::kept(&core.path_of(i).unwrap()).geometry.quarter_turns;
    assert_eq!((turns(0), turns(1)), (1, 0), "twin: the other picture of the scan did not turn");
    // An edge drawn in: both pictures keep their edits.
    let mut moved = strip_of(text(&folder), core.photo_paths()[1].clone()).unwrap();
    moved.frames[0].x += 0.05;
    moved.frames[0].width -= 0.05;
    core.cut_strips(text(&folder), vec![moved]).unwrap();
    core.open_roll(text(&folder)).unwrap();
    assert_eq!(turns(0), 1);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_scan_prepared_whole_hands_its_settings_to_its_pictures() {
    let Some((root, core)) = roll("strips-handed", 0, None) else { return crate::skipped("SKIPPED a prepared scan cut: no device") };
    let folder = root.join("roll");
    let scan = folder.join("A.png");
    halves(&scan);
    core.open_roll(text(&folder)).unwrap();
    let film = crate::Film::Colour;
    core.prepare(film, core.default_stock(film).unwrap(), Window { x: 0.1, y: 0.1, width: 0.8, height: 0.8 }).unwrap();
    core.ask_photo(0);
    core.open_photo(0).unwrap();
    core.rotate(1).unwrap();
    core.cut_strips(text(&folder), vec![strip_of(text(&folder), text(&scan)).unwrap()]).unwrap();
    let cut = core.open_roll(text(&folder)).unwrap();
    assert_eq!((cut.photos.len(), cut.prepared.clone()), (2, vec![true, true]), "nothing to prepare again");
    let s = crate::roll::kept(&core.path_of(1).unwrap());
    assert_eq!((s.geometry.quarter_turns, s.geometry.measure_window), (1, None), "turned as its scan, its window its own");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_photo_added_alone_is_cut_in_the_app_s_own_folder() {
    let Some((root, core)) = roll("strips-loose", 0, None) else { return crate::skipped("SKIPPED a loose strip: no device") };
    let (dcim, apart) = (root.join("dcim"), root.join("apart"));
    std::fs::create_dir_all(&dcim).unwrap();
    std::fs::create_dir_all(&apart).unwrap();
    let scan = dcim.join("S.png");
    halves(&scan);
    let last = dcim.join("L.png");
    image::RgbImage::from_fn(60, 40, |x, y| image::Rgb([(x * 4) as u8, (y * 6) as u8, 90])).save(&last).unwrap();
    core.open_photos(text(&apart), vec![text(&scan), text(&last)]).unwrap();
    let cuts = core.cut_strips(text(&apart), strips_among(vec![text(&scan)])).unwrap();
    assert_eq!(cuts.len(), 2);
    assert_eq!(core.open_photos(text(&apart), Vec::new()).unwrap().photos, ["S-1.oniframe", "S-2.oniframe", "L.png"]);
    assert_eq!(dcim.read_dir().unwrap().count(), 2, "nothing lies beside the photo");
    std::fs::rename(&scan, dcim.join("away.png")).unwrap();
    assert!(crate::loose::loose_photos(text(&apart)) == [text(&last)], "a card out hides its pictures");
    std::fs::rename(dcim.join("away.png"), &scan).unwrap();
    assert_eq!(crate::loose::loose_photos(text(&apart))[..2], cuts, "twin: back, they are too");
    let _ = std::fs::remove_dir_all(&root);
}
