//! A single photo's base and whites: picked again, on either decode, on its own lights, the picture kept.

use super::*;

/// A base picked again after a channel's gain moved keeps that gain and re-lays the black at it: the picture does not
/// move, the gain being a translation the black follows.
#[test]
fn a_base_picked_again_keeps_the_gains_in_hand_and_the_picture() {
    let Some((root, core)) = roll("loose-gains", 0, None) else { return crate::skipped("SKIPPED gains and pick: no device") };
    let path = |p: &std::path::Path| p.to_string_lossy().into_owned();
    let (scans, apart) = (root.join("dcim"), root.join("support").join("Photos"));
    std::fs::create_dir_all(&scans).unwrap();
    let negative = scans.join("C.png");
    image::RgbImage::from_fn(300, 200, |x, y| match x < 60 {
        true => image::Rgb([214, 140, 96]),
        false => image::Rgb([(200 - (x + y) / 3) as u8, (60 + x / 3) as u8, (40 + y / 2) as u8]),
    })
    .save(&negative)
    .unwrap();
    core.open_photos(path(&apart), vec![path(&negative)]).expect("a loose negative");
    core.ask_photo(0);
    core.open_photo(0).expect("opened");
    core.pick_base(0.1, 0.5).expect("a first pick");
    let first = core.lock().settings().clone();
    let stops = |core: &crate::Core| core.lock().settings().gains.stops;
    let (rest, shown) = (stops(&core), core.render(96, false).expect("a render"));
    core.set_slider("filtration.red".into(), 0.4).expect("a gain moved by hand");
    let moved = stops(&core);
    assert_ne!(moved[0], rest[0], "the gain moved");
    assert_ne!(core.render(96, false).unwrap().rgba, shown.rgba, "moved alone, the gain moves the picture");
    core.pick_base(0.1, 0.5).expect("picked again");
    assert_eq!(stops(&core), moved, "the pick keeps the gains in hand");
    let near = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(0);
    // The balance is read again with the pick, which a frame's own light may settle elsewhere: the first one's is kept
    // here, so the picture compared is the windows' and the gains' alone.
    let mut same = core.lock().settings().clone();
    (same.print, same.balance_filters) = (first.print, first.balance_filters);
    let again = core.lock().developed(&same, 96).expect("a render");
    assert!(near(&again.rgba, &shown.rgba) <= 2, "picked at its gains, the picture is the one it was: {}", near(&again.rgba, &shown.rgba));
    let _ = std::fs::remove_dir_all(&root);
}

/// The camera's matrix turned off lays the photo on the RAW's own channels and asks the base again, the pick keeping the
/// decode; turned on, the matrix is back with the pick made on it.
#[test]
fn the_camera_matrix_turned_asks_the_base_again_on_the_decode_it_lays() {
    let Some((root, core)) = roll("loose-matrix", 0, None) else { return crate::skipped("SKIPPED the camera matrix: no device") };
    let path = |p: &std::path::Path| p.to_string_lossy().into_owned();
    let (scans, apart) = (root.join("dcim"), root.join("support").join("Photos"));
    std::fs::create_dir_all(&scans).unwrap();
    let negative = scans.join("M.png");
    image::RgbImage::from_fn(300, 200, |x, y| match x < 60 {
        true => image::Rgb([214, 140, 96]),
        false => image::Rgb([(200 - (x + y) / 3) as u8, (60 + x / 3) as u8, (40 + y / 2) as u8]),
    })
    .save(&negative)
    .unwrap();
    core.open_photos(path(&apart), vec![path(&negative)]).expect("a loose negative");
    core.ask_photo(0);
    core.open_photo(0).expect("opened");
    let picked = core.pick_base(0.1, 0.5).expect("a pick");
    assert!(!picked.awaiting_base && !core.lock().settings().camera_channels);
    let off = core.set_camera_matrix(false).expect("the matrix off");
    assert!(off.awaiting_base, "the base is asked again");
    assert!(core.lock().settings().camera_channels, "the frame reads the RAW's own channels");
    let again = core.pick_base(0.1, 0.5).expect("the pick again");
    assert!(!again.awaiting_base && core.lock().settings().camera_channels, "the pick keeps the decode");
    let reference = core.lock().settings().roll_reference.clone().expect("the reference");
    assert!(reference.camera_channels && reference.generic);
    // Turned back, each decode finds its own pick.
    let on = core.set_camera_matrix(true).expect("the matrix on");
    assert!(!on.awaiting_base && !core.lock().settings().camera_channels, "the first pick found again");
    let off = core.set_camera_matrix(false).expect("the matrix off again");
    assert!(!off.awaiting_base && core.lock().settings().camera_channels);
    let _ = std::fs::remove_dir_all(&root);
}

/// The first pick on a photo standing alone fits its whites onto its own lights, its film's proportions kept; the
/// extremes set each on its light, and the film's way sets them back.
#[test]
fn the_first_pick_fits_the_whites_on_the_photos_own_lights() {
    use crate::roll::Whites;
    let Some((root, core)) = roll("loose-span", 0, None) else { return crate::skipped("SKIPPED the whites: no device") };
    let path = |p: &std::path::Path| p.to_string_lossy().into_owned();
    let (scans, apart) = (root.join("dcim"), root.join("support").join("Photos"));
    std::fs::create_dir_all(&scans).unwrap();
    let negative = scans.join("S.png");
    image::RgbImage::from_fn(300, 200, |x, y| match x < 60 {
        true => image::Rgb([214, 140, 96]),
        false => image::Rgb([(200 - (x + y) / 3) as u8, (60 + x / 3) as u8, (40 + y / 2) as u8]),
    })
    .save(&negative)
    .unwrap();
    core.open_photos(path(&apart), vec![path(&negative)]).expect("a loose negative");
    core.ask_photo(0);
    core.open_photo(0).expect("opened");
    let spans = |core: &crate::Core| {
        let w = core.lock().settings().levels.windows();
        [0, 1, 2].map(|c| w[c].white - w[c].black)
    };
    let film = oni_settings::virtual_film::StockReference::laid_roll(None, false).expect("the generic film");
    let preset = film.spans();
    let proportion = |v: [f32; 3]| [v[0] / v[1], v[2] / v[1]];
    let picked = core.pick_base(0.1, 0.5).expect("a pick");
    assert_eq!((picked.whites, picked.measured), (Some(Whites::Film), true), "the first pick places the whites the film's way");
    let fitted = spans(&core);
    for (a, b) in proportion(fitted).into_iter().zip(proportion(preset)) {
        assert!((a - b).abs() < 1e-3, "the film's proportions are kept: {a} against {b}");
    }
    let axis = oni_settings::axis::graduation::span();
    assert!((fitted[1] - preset[1] * axis).abs() > 1e-3, "twin: a preset left as it came differs from a fitted one");
    let extremes = core.set_whites(Whites::Extremes).expect("the extremes");
    assert_eq!(extremes.whites, Some(Whites::Extremes));
    let own = proportion(spans(&core));
    assert!(own.into_iter().zip(proportion(preset)).any(|(a, b)| (a - b).abs() > 1e-3), "twin: each white on its own light leaves the proportions");
    core.set_whites(Whites::Film).expect("the preset");
    let back = spans(&core);
    assert!((0..3).all(|c| (back[c] - fitted[c]).abs() < 1e-4), "the preset's way comes back to what the pick laid: {back:?} for {fitted:?}");
    let _ = std::fs::remove_dir_all(&root);
}

/// A photo shot with its holder in the frame has its whites on its own lights, as the same photo without it has: the
/// holder, opaque, is no light of the film.
#[test]
fn a_holder_round_the_photo_never_stands_for_its_lights() {
    let Some((root, core)) = roll("loose-holder", 0, None) else { return crate::skipped("SKIPPED the holder: no device") };
    let path = |p: &std::path::Path| p.to_string_lossy().into_owned();
    let scans = root.join("dcim");
    std::fs::create_dir_all(&scans).unwrap();
    let whites = |name: &str, holder: u32| {
        let file = scans.join(name);
        image::RgbImage::from_fn(300, 200, |x, y| {
            if x < holder || y < holder || x >= 300 - holder || y >= 200 - holder {
                return image::Rgb([0, 0, 0]);
            }
            match x < 60 {
                true => image::Rgb([214, 140, 96]),
                false => image::Rgb([(200 - (x + y) / 3) as u8, (60 + x / 3) as u8, (40 + y / 2) as u8]),
            }
        })
        .save(&file)
        .unwrap();
        core.open_photos(path(&root.join(name).join("Photos")), vec![path(&file)]).expect("a loose negative");
        core.ask_photo(0);
        core.open_photo(0).expect("opened");
        core.pick_base(0.15, 0.5).expect("a pick");
        let s = core.lock().settings().clone();
        (path(&file), s.levels.windows().map(|w| w.white), s)
    };
    let (_, bare, _) = whites("B.png", 0);
    let (held, framed, s) = whites("H.png", 9);
    assert!((0..3).all(|c| (bare[c] - framed[c]).abs() < 0.02), "{framed:?} with the holder, {bare:?} without");
    // Twin: read to the frame's edges, the holder stands for its lights on every channel.
    let mut whole = crate::roll::start(&s);
    whole.geometry.measure_window = Some(s.geometry.crop);
    let read = oni_engine::measuring::measurer().unwrap().tails(&held, &whole).expect("the whole frame");
    let Some(oni_settings::frame::Lights::At(own)) = s.roll_reference.and_then(|r| r.lights) else { panic!("no light read") };
    assert!((0..3).all(|c| read[c] > own[c] + 0.1), "{read:?} for {own:?}");
    let _ = std::fs::remove_dir_all(&root);
}

/// One pick and one choice always lay one picture, whatever was picked, chosen or stretched back in between: the densest
/// film picked as the base, where the axis stops the whites, leaves no trace.
#[test]
fn a_base_picked_where_it_was_lays_the_same_picture_whatever_came_between() {
    use crate::roll::Whites;
    let Some((root, core)) = roll("loose-ratchet", 0, None) else { return crate::skipped("SKIPPED the picks: no device") };
    let path = |p: &std::path::Path| p.to_string_lossy().into_owned();
    let (scans, apart) = (root.join("dcim"), root.join("support").join("Photos"));
    std::fs::create_dir_all(&scans).unwrap();
    let negative = scans.join("R.png");
    image::RgbImage::from_fn(300, 200, |x, y| match x {
        0..60 => image::Rgb([214, 140, 96]),
        240.. => image::Rgb([3, 2, 1]),
        _ => image::Rgb([(200 - (x + y) / 3) as u8, (60 + x / 3) as u8, (40 + y / 2) as u8]),
    })
    .save(&negative)
    .unwrap();
    core.open_photos(path(&apart), vec![path(&negative)]).expect("a loose negative");
    core.ask_photo(0);
    core.open_photo(0).expect("opened");
    let ends = |core: &crate::Core| {
        let s = core.lock().settings().clone();
        (s.roll_reference.map(|r| (r.black, r.white)).unwrap(), s.levels.windows())
    };
    let near = |a: &oni_settings::levels::Levels, b: &oni_settings::levels::Levels| (a.black - b.black).abs() < 1e-4 && (a.white - b.white).abs() < 1e-4;
    let (film, dense) = ((0.1, 0.5), (0.95, 0.5));
    core.pick_base(film.0, film.1).expect("bare film");
    let first = ends(&core);
    core.set_whites(Whites::Extremes).expect("its lights");
    let first_lights = ends(&core);
    for _ in 0..4 {
        core.pick_base(dense.0, dense.1).expect("the densest");
        // Twin: the densest film picked lays another picture, so the first one found again is laid anew.
        assert!((ends(&core).0.0[1] - first.0.0[1]).abs() > 0.1);
        core.set_whites(Whites::Film).unwrap();
        core.set_camera_matrix(false).expect("the other decode");
        core.pick_base(dense.0, dense.1).expect("the densest there");
        core.set_camera_matrix(true).expect("back");
        core.pick_base(film.0, film.1).expect("bare film again");
        let again = ends(&core);
        assert_eq!(again.0, first.0, "on its film");
        assert!(again.1.iter().zip(&first.1).all(|(a, b)| near(a, b)), "{:?} for {:?}", again.1, first.1);
        core.set_whites(Whites::Extremes).unwrap();
        assert_eq!(ends(&core).0, first_lights.0, "on its lights");
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// A channel stretched by hand narrows from its black alone; a base picked again and the whites placed otherwise keep it
/// as a share of the span they lay.
#[test]
fn a_stretch_stays_a_share_of_the_span_through_picks_and_whites() {
    use crate::roll::Whites;
    let Some((root, core)) = roll("loose-stretch", 0, None) else { return crate::skipped("SKIPPED the stretch: no device") };
    let path = |p: &std::path::Path| p.to_string_lossy().into_owned();
    let (scans, apart) = (root.join("dcim"), root.join("support").join("Photos"));
    std::fs::create_dir_all(&scans).unwrap();
    let negative = scans.join("C.png");
    image::RgbImage::from_fn(300, 200, |x, y| match x < 60 {
        true => image::Rgb([214, 140, 96]),
        false => image::Rgb([(200 - (x + y) / 3) as u8, (60 + x / 3) as u8, (40 + y / 2) as u8]),
    })
    .save(&negative)
    .unwrap();
    core.open_photos(path(&apart), vec![path(&negative)]).expect("a loose negative");
    core.ask_photo(0);
    core.open_photo(0).expect("opened");
    core.pick_base(0.1, 0.5).expect("a pick");
    let spans = |core: &crate::Core| core.lock().settings().levels.windows().map(|w| w.white - w.black);
    let share = |core: &crate::Core| {
        let r = core.lock().settings().roll_reference.clone().unwrap();
        let own = spans(core);
        [0, 1, 2].map(|c| own[c] / ((r.white[c] - r.black[c]) * oni_settings::axis::graduation::span()))
    };
    let panel = core.panel().expect("the panel");
    assert!(panel.iter().flat_map(|b| &b.controls).any(|c| matches!(c, crate::panel::Control::Slider { id, .. } if id == "stretch.red")), "the stretch is shown");
    let black = core.lock().settings().levels.red.black;
    let (laid, shown) = (spans(&core), core.render(96, false).expect("a render"));
    core.set_slider("stretch.red".into(), 0.9).expect("the stretch moved by hand");
    let (moved, kept) = (spans(&core), share(&core));
    assert!(moved[0] < laid[0] - 1e-3 && moved[1] == laid[1] && moved[2] == laid[2], "{moved:?} from {laid:?}");
    assert_eq!(core.lock().settings().levels.red.black, black, "the anchored black stays");
    assert_ne!(core.render(96, false).unwrap().rgba, shown.rgba, "the stretch moves the picture");
    core.pick_base(0.1, 0.5).expect("picked again");
    assert!(spans(&core).iter().zip(&moved).all(|(a, b)| (a - b).abs() < 1e-4), "the same film, the same windows");
    core.set_whites(Whites::Extremes).expect("its lights");
    let there = share(&core);
    assert!((0..3).all(|c| (there[c] - kept[c]).abs() < 1e-3), "{there:?} for {kept:?}");
    // Twin: the span itself is another there, so its share is what was kept.
    assert!((0..3).any(|c| (spans(&core)[c] - moved[c]).abs() > 1e-3));
    let _ = std::fs::remove_dir_all(&root);
}

/// A gain is a translation the window follows: the photo laid on no gain renders as the one on gains whose shift its
/// black and white carry, to a code's rounding; the gains alone, their window left, move it.
#[test]
fn a_gain_the_window_follows_moves_no_pixel() {
    let Some((root, core)) = roll("loose-no-gain", 0, None) else { return crate::skipped("SKIPPED the gains: no device") };
    let path = |p: &std::path::Path| p.to_string_lossy().into_owned();
    let (scans, apart) = (root.join("dcim"), root.join("support").join("Photos"));
    std::fs::create_dir_all(&scans).unwrap();
    let negative = scans.join("C.png");
    image::RgbImage::from_fn(300, 200, |x, y| match x < 60 {
        true => image::Rgb([214, 140, 96]),
        false => image::Rgb([(200 - (x + y) / 3) as u8, (60 + x / 3) as u8, (40 + y / 2) as u8]),
    })
    .save(&negative)
    .unwrap();
    core.open_photos(path(&apart), vec![path(&negative)]).expect("a loose negative");
    core.ask_photo(0);
    core.open_photo(0).expect("opened");
    core.pick_base(0.1, 0.5).expect("a pick");
    let mut st = core.lock();
    let s = st.settings().clone();
    assert_eq!(s.gains.stops, [0.0; 3], "a photo laid on the generic film carries no gain");
    let flat = st.developed(&s, 128).unwrap();
    let gains = [-1.3f32, 0.0, 0.8];
    let by = gains.map(|g| oni_measure::auto_levels::shift(g, s.mode) * oni_settings::axis::graduation::span());
    let mut gained = s.clone();
    gained.gains.stops = gains;
    let mut windows = [&mut gained.levels.red, &mut gained.levels.green, &mut gained.levels.blue];
    for (c, w) in windows.iter_mut().enumerate() {
        w.black += by[c];
        w.white += by[c];
    }
    let furthest = |p: &crate::Picture| p.rgba.iter().zip(&flat.rgba).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
    assert!(furthest(&st.developed(&gained, 128).unwrap()) <= 1, "the window followed the gains");
    // Twin: the same gains with the window left where it was move the picture.
    let mut lost = s.clone();
    lost.gains.stops = gains;
    assert!(furthest(&st.developed(&lost, 128).unwrap()) > 40);
    drop(st);
    let _ = std::fs::remove_dir_all(&root);
}

/// A single photo laid before today's film takes it as it is read, its base, its lights and the hand's stretch kept.
#[test]
fn a_photo_kept_on_a_former_film_takes_todays_as_it_is_read() {
    let Some((root, core)) = roll("loose-former", 0, None) else { return crate::skipped("SKIPPED a former film: no device") };
    let path = |p: &std::path::Path| p.to_string_lossy().into_owned();
    let (scans, apart) = (root.join("dcim"), root.join("support").join("Photos"));
    std::fs::create_dir_all(&scans).unwrap();
    let negative = scans.join("F.png");
    image::RgbImage::from_fn(300, 200, |x, y| match x < 60 {
        true => image::Rgb([214, 140, 96]),
        false => image::Rgb([(200 - (x + y) / 3) as u8, (60 + x / 3) as u8, (40 + y / 2) as u8]),
    })
    .save(&negative)
    .unwrap();
    core.open_photos(path(&apart), vec![path(&negative)]).expect("a loose negative");
    core.ask_photo(0);
    core.open_photo(0).expect("opened");
    core.pick_base(0.1, 0.5).expect("a pick");
    let today = core.lock().settings().clone();
    let axis = oni_settings::axis::graduation::span();
    // The sidecar as a former build wrote it: a longer blue under the film, and a stretch of the hand's on it.
    let r = today.roll_reference.clone().expect("the reference");
    let film = r.film.map(|f| [f[0], f[1], f[1] * 1.12]);
    let former = oni_settings::span::placed(oni_settings::frame::RollReference { film, ..r.clone() });
    let was = [0, 1, 2].map(|c| (former.white[c] - former.black[c]) * axis * [1.0, 1.0, 0.8][c]);
    let sidecar = std::fs::read_dir(&apart).unwrap().map(|e| e.unwrap().path()).find(|p| path(p).ends_with("F.png.json")).expect("its sidecar");
    let reopened = |version: i64| {
        core.lock().store.flush();
        let mut d: serde_json::Value = serde_json::from_slice(&std::fs::read(&sidecar).unwrap()).unwrap();
        d["version"] = version.into();
        let s = &mut d["settings"];
        (s["rollReference"]["film"], s["rollReference"]["white"]) = (serde_json::json!(former.film), serde_json::json!(former.white));
        for (c, name) in ["red", "green", "blue"].into_iter().enumerate() {
            let black = today.levels.windows()[c].black;
            (s["levels"][name]["black"], s["levels"][name]["white"]) = (black.into(), (black + was[c]).into());
        }
        std::fs::write(&sidecar, serde_json::to_vec(&d).unwrap()).unwrap();
        core.open_photos(path(&apart), vec![]).expect("the single photos again");
        core.ask_photo(0);
        core.open_photo(0).expect("opened again");
        core.lock().settings().clone()
    };
    let near = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-3);
    let spans = |s: &oni_settings::PipelineSettings| s.levels.windows().map(|w| w.white - w.black);
    let version = oni_settings::migrate::chain::ONE_FILM_VERSION;
    let read = reopened(version - 1);
    let on = read.roll_reference.clone().expect("the reference");
    assert_eq!((on.film, on.base, on.lights), (r.film, r.base, r.lights), "today's film on the base and the lights it had");
    let laid = [0, 1, 2].map(|c| (r.white[c] - r.black[c]) * axis * [1.0, 1.0, 0.8][c]);
    assert!(near(spans(&read), laid), "{:?} for {laid:?}", spans(&read));
    // Twin: the same sidecar of today's format stays on the film it names.
    let kept = reopened(version);
    assert!(near(spans(&kept), was) && !near(was, laid), "{:?} for {was:?}", spans(&kept));
    let _ = std::fs::remove_dir_all(&root);
}
