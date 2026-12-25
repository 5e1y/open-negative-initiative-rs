//! A single photo's type, each pictured as it is laid.

use super::*;
use crate::roll::Film;

const FILMS: [Film; 3] = [Film::Colour, Film::Monochrome, Film::Digital];

/// Each type of a photo is pictured as `set_film` lays it, its bare film found and its lights read alike, and picturing
/// lays nothing.
#[test]
fn each_type_of_a_single_photo_is_pictured_as_it_is_laid() {
    let Some((root, core)) = roll("loose-films", 0, None) else { return crate::skipped("SKIPPED the types pictured: no device") };
    let path = |p: &std::path::Path| p.to_string_lossy().into_owned();
    let (scans, apart) = (root.join("dcim"), root.join("support").join("Photos"));
    std::fs::create_dir_all(&scans).unwrap();
    // A negative showing its rebate, and a RAW, whose digital reading is another decode than its negative one.
    let rebate = scans.join("N.png");
    crate::roll::tests::bases::negative(&rebate, 1, true);
    let raw = scans.join("R.dng");
    oni_fixtures::dng::mosaic_dng(&raw);
    core.open_photos(path(&apart), vec![path(&rebate), path(&raw)]).expect("two single photos");
    let mut bases = 0;
    for i in 0..2 {
        core.ask_photo(i);
        core.open_photo(i).expect("opened");
        let shown = || core.render(96, false).expect("a render").rgba;
        let pictured = |f: Film| core.film_picture(i, f, 96).expect("a picture").expect("the open photo").rgba;
        for from in FILMS {
            core.set_film(from).expect("a type");
            let before = core.lock().settings().clone();
            let plain = shown();
            let pictures = FILMS.map(pictured);
            assert_eq!(*core.lock().settings(), before, "nothing laid");
            assert!(shown() == plain, "the photo as it stood");
            for (to, seen) in FILMS.iter().zip(&pictures) {
                let laid = core.set_film(*to).expect("laid");
                bases += u32::from(*to == Film::Colour && !laid.awaiting_base);
                assert!(shown() == *seen, "photo {i}, {from:?} to {to:?} as pictured");
                // Twin: another type draws another picture.
                assert!(*to == from || *seen != plain, "photo {i}, {to:?} is not {from:?}");
                core.set_film(from).expect("back");
            }
        }
    }
    assert!(bases > 0, "the bare film was found and laid on one of them");
    assert!(core.film_picture(0, Film::Colour, 96).expect("no fault").is_none(), "another photo's is not drawn");
    core.behind.idle();
    let _ = std::fs::remove_dir_all(&root);
}

/// The mirror is pictured as it is laid, on a photo turned too, whichever way it stands.
#[test]
fn the_mirror_is_pictured_as_it_is_laid() {
    let Some((root, core)) = crate::roll::tests::prepared("mirror-pictured") else { return crate::skipped("SKIPPED the mirror pictured: no device") };
    core.ask_photo(1);
    core.open_photo(1).expect("opened");
    core.rotate(1).expect("turned");
    let shown = || core.render(96, false).expect("a render").rgba;
    let pictured = |on: bool| core.mirror_picture(1, on, 96).expect("a picture").expect("the open photo").rgba;
    let before = core.lock().settings().clone();
    let (plain, mirrored) = (pictured(false), pictured(true));
    assert_eq!(*core.lock().settings(), before, "nothing laid");
    assert!(plain == shown() && plain != mirrored, "as it stands, and the other way");
    core.mirror().expect("mirrored");
    assert!(shown() == mirrored, "as pictured");
    assert!(pictured(false) == plain && pictured(true) == mirrored, "each way keeps its picture once laid");
    assert!(core.mirror_picture(0, true, 96).expect("no fault").is_none(), "another photo's is not drawn");
    core.behind.idle();
    let _ = std::fs::remove_dir_all(&root);
}
