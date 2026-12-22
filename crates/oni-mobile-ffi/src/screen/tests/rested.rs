//! A digital photo behind the hand's rest: zoomed it ends sharp on its full scan, and the films beside its own stand made.

use super::carried::{asked, painter};
use super::*;

/// The scans the engine has made for a frame, those ahead left out.
fn scans(core: &Core) -> u32 {
    core.engine.lock().expect("the engine").scans_made()
}

#[test]
fn a_digital_photo_ends_sharp_and_the_films_beside_its_own_land_at_once() {
    let Some((root, core)) = crate::roll::tests::roll("rested", 0, None) else { return crate::skipped("SKIPPED the work at rest: no device") };
    // The kernels' own warming renders scans too: past it, only this test's are counted.
    core.warmed();
    let photo = root.join("D.png");
    image::RgbImage::from_fn(3000, 600, |x, y| match x > 2700 {
        true => image::Rgb([255, 255, 255]),
        false => image::Rgb([(40 + x / 15) as u8, (60 + y / 4) as u8, (220 - x / 15) as u8]),
    })
    .save(&photo)
    .expect("a positive");
    let path = photo.to_string_lossy().into_owned();
    core.open_photos(root.join("support").join("Photos").to_string_lossy().into_owned(), vec![path.clone()]).expect("a single photo");
    core.ask_photo(0);
    core.open_photo(0).expect("the digital photo");
    let on = core.set_stock("kodak-portra400".into()).expect("a virtual film");
    assert_eq!(on.laid_film, Some(crate::roll::Film::Digital));
    core.screens.view(|look| look.stage_on((120.0, 200.0), Bands::default()));
    let mut p = painter(&core);

    // At 100 % the frame reads the full resolution's scan: the preview's stands in until its bands are made.
    let reading = Reading::of(&asked(&core).settings);
    let full = core.engine.full(render::decode_for(Path::new(&path), reading.clone(), oni_decode::HALF).expect("decoded")).expect("on the GPU");
    *p.whole.lock().expect("the full resolution") = Some((path, reading, full));
    core.glide(core.toggled(40.0, 100.0));
    let zoomed = Job { coarse: false, ..asked(&core) };
    p.ready(&zoomed).expect("the picture at 100 %");
    p.rests(&zoomed);
    assert!(p.rest.provisional, "twin: with no work at rest the zoomed photo stays on its preview");
    let again = (0..200).find_map(|_| p.at_rest()).expect("asked again once its full scan is made");
    p.landing = None;
    p.ready(&again).expect("laid again");
    assert!(!p.rest.provisional, "sharp");

    // The films beside its own, once their row is on the screen.
    let row: Vec<String> = core.stocks(crate::roll::Film::Digital).into_iter().flat_map(|b| b.stocks).map(|k| k.key).collect();
    let at = row.iter().position(|k| k == "kodak-portra400").expect("in the row");
    let laid = |p: &mut Painter, key: &str| {
        core.set_stock(key.into()).expect("another film");
        let before = scans(&core);
        let job = Job { to: Some(Viewport::default()), ..asked(&core) };
        p.ready(&job).expect("on that film");
        (scans(&core) - before, job)
    };
    core.films_shown(true);
    p.rest.tries = core.screens.tries.clone();
    p.rests(&Job { to: Some(Viewport::default()), ..asked(&core) });
    assert_eq!(p.rest.films.len(), 4);
    for _ in 0..200 {
        if p.rest.films.is_empty() {
            break;
        }
        p.at_rest();
    }
    assert!(p.rest.films.is_empty(), "all four scanned");
    assert_eq!(laid(&mut p, &row[at + 1]).0, 0, "the next film's scan stood made");
    // Twin: a film further off is scanned under the tap.
    assert_eq!(laid(&mut p, &row[at + 6]).0, 1);
    // A hand still moving asks for none.
    let job = laid(&mut p, &row[at + 2]).1;
    p.rests(&Job { edit: true, ..job });
    assert!(p.rest.films.is_empty());
    let _ = std::fs::remove_dir_all(&root);
}
