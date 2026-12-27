//! A digital photo shown in its film and its white: one place for its render, its preview and what a finger lays on it.

use super::*;

#[test]
fn a_photo_in_its_film_is_placed_pictured_and_healed_where_it_shows() {
    let Some((root, core)) = roll("edges", 0, None) else {
        return crate::skipped("SKIPPED the film's edge: no device");
    };
    let shot = root.join("dcim").join("D.png");
    std::fs::create_dir_all(shot.parent().unwrap()).unwrap();
    image::RgbImage::from_fn(900, 600, |x, y| image::Rgb([(x / 5) as u8, (y / 4) as u8, 120])).save(&shot).unwrap();
    let path = |p: &Path| p.to_string_lossy().into_owned();
    core.open_photos(path(&root.join("support").join("Photos")), vec![path(&shot)]).expect("a loose photo");
    core.stage(1080, 1920);
    core.ask_photo(0);
    core.open_photo(0).expect("the digital photo");
    core.set_film(crate::roll::Film::Digital).expect("read as digital");
    let bare = core.render(900, false).expect("rendered");
    let edge = "film.edge".to_string();
    // A choice's picture is the photo as the choice then lays it.
    let pictured = core.choice_picture(0, edge.clone(), Some("film-white".into()), 450).unwrap().expect("pictured");
    core.choose(edge.clone(), Some("film-white".into())).expect("laid");
    let laid = core.render(450, false).expect("rendered");
    assert_eq!((pictured.width, pictured.height), (laid.width, laid.height));
    assert_eq!(pictured.rgba, laid.rgba);
    assert_eq!(&laid.rgba[..3], &[255; 3], "white to the corner");
    // The place read from the header, the preview and the render share one shape, which the bare photo has not.
    let shape = |w: u32, h: u32| f64::from(w) / f64::from(h);
    assert_eq!(core.flush(), None, "written");
    let at = core.placed(0).expect("a place").photo;
    let shown = (at.right - at.left) / (at.bottom - at.top);
    let preview = core.photo_preview(0, 300).expect("its file read small");
    for (w, h) in [(preview.width, preview.height), (laid.width, laid.height)] {
        assert!((shape(w, h) - shown).abs() < 0.01, "{w} by {h} against {shown}");
    }
    assert!((shape(bare.width, bare.height) - shown).abs() > 0.02, "the edge changes the shape");
    assert_eq!(preview.rgba[3], 0, "the edge's room is clear");
    // A stroke painted on the picture's point lies on the same point of the scan, the film's width taken off.
    core.paint_dust(vec![0.25, 0.25], 0.02).expect("painted");
    let ring = core.dust().expect("the dust").spots[0].at;
    assert!((ring.x + ring.width / 2.0 - 0.25).abs() < 0.005 && (ring.y + ring.height / 2.0 - 0.25).abs() < 0.005, "{ring:?}");
    let on_scan = core.lock().settings().corrections[0].stroke[0];
    assert!((on_scan.x - 0.225).abs() < 0.01, "{on_scan:?}");
    assert!((on_scan.x - 0.25).abs() > 0.01, "twin: read as if the picture had no edge");
    let _ = std::fs::remove_dir_all(&root);
}
