use crate::roll::tests::roll;

mod bases;
mod films;

/// Loose photos open with no roll of their own: each laid on its film as its preview reads, colour or black and
/// white, its sidecar in the app's folder and none beside it; a film named keeps the base picked.
#[test]
fn loose_photos_lay_each_on_its_film_and_keep_their_sidecars_apart() {
    let Some((root, core)) = roll("loose", 0, None) else { return crate::skipped("SKIPPED loose photos: no device") };
    let (scans, apart) = (root.join("dcim"), root.join("support").join("Photos"));
    std::fs::create_dir_all(&scans).unwrap();
    let colour = scans.join("C.png");
    let mono = scans.join("M.png");
    image::RgbImage::from_fn(300, 200, |x, y| match x < 60 {
        true => image::Rgb([214, 140, 96]),
        false => image::Rgb([(200 - (x + y) / 6) as u8, (50 + x / 6) as u8, (40 + y / 4) as u8]),
    })
    .save(&colour)
    .unwrap();
    image::RgbImage::from_fn(300, 200, |x, y| {
        let v = 40.0 + (f64::from(x) + f64::from(y)) / 3.0;
        image::Rgb([v as u8, (v * 0.9) as u8, (v * 0.8) as u8])
    })
    .save(&mono)
    .unwrap();
    // A positive: varied hues, its lights white.
    let digital = scans.join("D.png");
    image::RgbImage::from_fn(300, 200, |x, y| match x > 270 {
        true => image::Rgb([255, 255, 255]),
        false => image::Rgb([(40 + x * 2 / 3) as u8, (60 + y) as u8, (220 - x * 2 / 3) as u8]),
    })
    .save(&digital)
    .unwrap();
    let path = |p: &std::path::Path| p.to_string_lossy().into_owned();
    let opened = core.open_photos(path(&apart), vec![path(&digital), path(&mono), path(&colour)]).expect("the loose photos");
    assert_eq!(opened.photos, ["D.png", "M.png", "C.png"]);
    assert!(opened.prepared.iter().all(|p| *p), "{:?}", opened.prepared);
    let modes: Vec<_> = [&digital, &mono, &colour].map(|p| crate::roll::kept(&path(p)).mode).into();
    use oni_settings::ConversionMode::{Digital, Monochrome, Negative};
    assert_eq!(modes, [Digital, Monochrome, Negative]);
    assert!(["C", "M", "D"].iter().all(|n| !scans.join(format!("{n}.png.json")).exists()), "nothing written beside the photos");
    assert!(std::fs::read_dir(&apart).unwrap().filter_map(Result::ok).filter(|e| e.path().extension().is_some_and(|x| x == "json")).count() >= 3);
    // Reopened by its folder, as a cold launch does: the same photos, already laid.
    let again = core.open_roll(path(&apart)).expect("reopened");
    assert_eq!(again.photos, ["D.png", "M.png", "C.png"]);
    // The digital photo: no base, shot on the neutral film, then on the film a stock names.
    core.ask_photo(0);
    let shot = core.open_photo(0).expect("the digital photo");
    assert!(!shot.has_base && shot.laid_film == Some(crate::roll::Film::Digital), "{:?}", shot.stock);
    let on = core.set_stock("kodak-portra400".into()).expect("a virtual film");
    assert_eq!(on.stock.as_deref(), Some("kodak-portra400"));
    // Misread, it is read as a colour negative, its base asked, and back.
    let negative = core.set_film(crate::roll::Film::Colour).expect("read as a negative");
    assert!(negative.window.is_some(), "its window found, as an opening finds it");
    assert!(negative.laid_film == Some(crate::roll::Film::Colour), "{:?}", negative.laid_film);
    assert!(negative.awaiting_base, "base asked");
    let back = core.set_film(crate::roll::Film::Digital).expect("read as digital again");
    assert!(!back.has_base && back.laid_film == Some(crate::roll::Film::Digital));
    core.ask_photo(2);
    let photo = core.open_photo(2).expect("the colour photo");
    assert!(photo.awaiting_base && photo.stock.is_none());
    let picked = core.pick_base(0.1, 0.5).expect("a pick");
    assert!(!picked.awaiting_base);
    let film = |core: &crate::Core| core.lock().settings().roll_reference.as_ref().and_then(|r| r.film);
    let laid = film(&core);
    let on = core.set_stock("kodak-gold200".into()).expect("a film named");
    assert!(!on.awaiting_base && film(&core) != laid && on.stock.as_deref() == Some("kodak-gold200"), "the base kept, on its own proportions");
    let generic = core.set_stock("kodak-portra400".into()).expect("another film");
    assert!(film(&core) == laid && !generic.awaiting_base, "a film stating none is back on the generic one's");
    let _ = std::fs::remove_dir_all(&root);
}

/// A roll's photo opened among the single photos has a sidecar in each place: edited alone it moves only its own,
/// and back on its roll it reads the roll's, never the other's.
#[test]
fn a_rolls_photo_opened_alone_keeps_a_sidecar_of_its_own() {
    let Some((root, core)) = crate::roll::tests::prepared("loose-of-roll") else {
        return crate::skipped("SKIPPED a roll's photo alone: no device or nothing read");
    };
    let path = |p: &std::path::Path| p.to_string_lossy().into_owned();
    let (folder, apart) = (root.join("roll"), root.join("support").join("Photos"));
    let photo = path(&folder.join("N1.png"));
    let on_roll = crate::roll::kept(&photo);
    let beside = std::fs::read(folder.join("N1.png.json")).expect("the roll's sidecar");
    let opened = core.open_photos(path(&apart), vec![photo.clone()]).expect("opened alone");
    assert_eq!(opened.prepared, [true], "laid on its own film");
    core.ask_photo(0);
    let alone = core.open_photo(0).expect("the photo alone");
    assert!(alone.linked.is_none() && alone.awaiting_base, "nothing of the roll's measure or base");
    let laid = crate::roll::kept(&photo);
    core.set_slider("lighting.exposure".into(), 0.8).expect("edited alone");
    // Back on its roll, the edit written as the photo closed: the roll's sidecar is as it was and reads its own.
    core.open_roll(path(&folder)).expect("back on the roll");
    assert_eq!(std::fs::read(folder.join("N1.png.json")).unwrap(), beside, "the roll's sidecar untouched");
    assert_eq!(crate::roll::kept(&photo), on_roll, "the roll reads its own");
    // Twin: the single photos opened again read the edit made alone.
    core.open_roll(path(&apart)).expect("the single photos again");
    let edited = crate::roll::kept(&photo);
    assert_ne!(edited.print.exposure, laid.print.exposure, "the edit alone kept in its own sidecar");
    let _ = std::fs::remove_dir_all(&root);
}

/// Photos standing alone read together: the open one and the one chosen take the same proportions over their own blacks, each
/// on a reference of its own, the other's sidecar written; one whose base is not answered is not offered.
#[test]
fn photos_standing_alone_read_together_take_the_same_proportions_each_on_its_own_reference() {
    let Some((root, core)) = roll("loose-together", 0, None) else { return crate::skipped("SKIPPED the widths together: no device") };
    let path = |p: &std::path::Path| p.to_string_lossy().into_owned();
    let (scans, apart) = (root.join("dcim"), root.join("support").join("Photos"));
    std::fs::create_dir_all(&scans).unwrap();
    let make = |name: &str, bright: u32| {
        let file = scans.join(name);
        image::RgbImage::from_fn(300, 200, |x, y| match x < 60 {
            true => image::Rgb([214, 140, 96]),
            false => image::Rgb([(220 - (x + y) / 6 - bright).min(255) as u8, (50 + x / 6 + bright / 4) as u8, (40 + y / 4) as u8]),
        })
        .save(&file)
        .unwrap();
        path(&file)
    };
    let (a, b, c) = (make("A.png", 0), make("B.png", 14), make("C.png", 7));
    let roll = core.open_photos(path(&apart), vec![a.clone(), b.clone(), c.clone()]).expect("loose negatives");
    let index = |p: &str| roll.photos.iter().position(|x| p.ends_with(x.as_str())).expect("listed") as u32;
    let (ia, ib, ic) = (index(&a), index(&b), index(&c));
    for i in [ia, ib] {
        core.ask_photo(i);
        core.open_photo(i).expect("opened");
        core.pick_base(0.1, 0.5).unwrap_or_else(|e| panic!("pick on {i} of {:?}: {e:?}", (ia, ib, ic)));
    }
    core.ask_photo(ia);
    core.open_photo(ia).expect("back on the first");
    assert!(!core.readable_together()[ic as usize], "a photo whose base is not answered is not offered");
    assert!(core.readable_together()[ib as usize]);
    // Each channel's span over green's.
    let over_green = |w: [oni_settings::levels::Levels; 3]| [0, 1, 2].map(|c| (w[c].white - w[c].black) / (w[1].white - w[1].black));
    let spans = |p: &str| over_green(crate::roll::kept(p).levels.windows());
    let before = (spans(&a), spans(&b));
    // Read with no other photo, it stays as it was: nothing says it is linked.
    let had = core.lock().settings().clone();
    assert!(core.read_together(Vec::new()).is_err() && core.read_together(vec![ic]).is_err());
    assert_eq!(*core.lock().settings(), had);
    core.read_together(vec![ib]).expect("read together");
    let (sa, sb) = (spans(&a), spans(&b));
    let live = over_green(core.lock().settings().levels.windows());
    assert!((0..3).all(|k| (live[k] - sb[k]).abs() < 1e-3 || (live[k] - sa[k]).abs() < 1e-3), "the open photo's windows stand where its sidecar's do");
    assert!((0..3).all(|k| (sa[k] - sb[k]).abs() < 1e-3), "the same proportions over each photo's own black: {sa:?} {sb:?}");
    // Twin: read alone, the two stood on proportions of their own.
    assert!((0..3).any(|k| (before.0[k] - before.1[k]).abs() > 1e-3), "{before:?}");
    let (ra, rb) = (crate::roll::kept(&a).roll_reference.unwrap(), crate::roll::kept(&b).roll_reference.unwrap());
    assert_ne!(ra.id, rb.id, "each on a reference of its own: no roll is made");
    let _ = std::fs::remove_dir_all(&root);
}

/// The single photos' list outlives a file away and drops only what is forgotten; a photo's tile is drawn at the side
/// asked on what was made of it alone, whatever roll is open.
#[test]
fn the_single_photos_list_keeps_a_file_away_and_draws_each_tile_on_its_own_sidecar() {
    let Some((root, core)) = crate::roll::tests::prepared("loose-list") else {
        return crate::skipped("SKIPPED the single photos' list: no device or nothing read");
    };
    let path = |p: &std::path::Path| p.to_string_lossy().into_owned();
    let (folder, apart) = (root.join("roll"), path(&root.join("support").join("Photos")));
    let (one, two) = (path(&folder.join("N1.png")), path(&folder.join("N2.png")));
    assert!(super::loose_photos(apart.clone()).is_empty(), "nothing opened alone yet");
    core.open_photos(apart.clone(), vec![one.clone(), two.clone()]).expect("two alone");
    core.open_roll(path(&folder)).expect("their roll");
    assert_eq!(super::loose_photos(apart.clone()), [one.clone(), two.clone()]);
    // Its card out, the photo leaves the pile; opening another keeps its place, and it is back with its card.
    let away = root.join("away.png");
    std::fs::rename(&two, &away).unwrap();
    assert_eq!(super::loose_photos(apart.clone()), std::slice::from_ref(&one));
    assert_eq!(core.open_photos(apart.clone(), vec![one.clone()]).expect("the other alone").photos, ["N1.png"]);
    std::fs::rename(&away, &two).unwrap();
    assert_eq!(super::loose_photos(apart.clone()), [one.clone(), two.clone()]);
    core.ask_photo(0);
    core.open_photo(0).expect("the photo alone");
    core.pick_base(0.05, 0.05).expect("a pick");
    core.set_slider("lighting.exposure".into(), 1.5).expect("edited alone");
    core.open_roll(path(&folder)).expect("their roll again");
    let on_roll = core.thumbnail(1, 0).expect("the roll's tile");
    let small = core.loose_tile(apart.clone(), one.clone(), on_roll.width.max(on_roll.height)).expect("its own tile");
    assert_eq!((small.width, small.height), (on_roll.width, on_roll.height));
    assert_ne!(small.rgba, on_roll.rgba, "twin: the roll's tile is another picture");
    assert_eq!(core.loose_tile(apart.clone(), one.clone(), 200).expect("a smaller one").width, 200);
    super::forget_photos(apart.clone(), vec![one.clone()]).expect("one forgotten");
    assert_eq!(super::loose_photos(apart), [two]);
    assert!(std::path::Path::new(&one).is_file(), "the photo itself is never touched");
    let _ = std::fs::remove_dir_all(&root);
}
