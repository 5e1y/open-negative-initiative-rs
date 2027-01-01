//! A single photo's base and whites: picked again, on its own lights, the picture kept.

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
        false => image::Rgb([(200 - (x + y) / 6) as u8, (50 + x / 6) as u8, (40 + y / 4) as u8]),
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

/// The first pick on a photo standing alone reads its spreads on the photo; its film's proportions fit its own lights, the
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
        false => image::Rgb([(200 - (x + y) / 6) as u8, (50 + x / 6) as u8, (40 + y / 4) as u8]),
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
    assert_eq!((picked.whites, picked.linked), (Some(Whites::Straightened), None), "the first pick reads the photo alone");
    assert_eq!(picked.conversions, [Whites::Straightened, Whites::Camps, Whites::Regards, Whites::Jury, Whites::Extremes]);
    let on_film = core.set_whites(Whites::Film).expect("its film's");
    assert_eq!(on_film.conversions[0], Whites::Film, "offered while the photo stands there");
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
                false => image::Rgb([(200 - (x + y) / 6) as u8, (50 + x / 6) as u8, (40 + y / 4) as u8]),
            }
        })
        .save(&file)
        .unwrap();
        core.open_photos(path(&root.join(name).join("Photos")), vec![path(&file)]).expect("a loose negative");
        core.ask_photo(0);
        core.open_photo(0).expect("opened");
        core.pick_base(0.15, 0.5).expect("a pick");
        let s = core.lock().settings().clone();
        (path(&file), s.roll_reference.as_ref().and_then(|r| r.own).expect("its lights").lights, s)
    };
    let (_, bare, _) = whites("B.png", 0);
    let (held, framed, s) = whites("H.png", 9);
    assert!((0..3).all(|c| (bare[c] - framed[c]).abs() < 0.02), "{framed:?} with the holder, {bare:?} without");
    // Twin: read to the frame's edges, the holder stands for its lights on every channel.
    let mut whole = crate::roll::start(&s);
    whole.geometry.measure_window = Some(oni_settings::geometry::read_as(s.geometry.crop));
    let read = oni_engine::measuring::measurer().unwrap().tails(&held, &whole).expect("the whole frame");
    assert!((0..3).all(|c| read[c] > framed[c] + 0.1), "{read:?} for {framed:?}");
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
        _ => image::Rgb([(200 - (x + y) / 6) as u8, (50 + x / 6) as u8, (40 + y / 4) as u8]),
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
    core.set_whites(Whites::Film).expect("its film's");
    let first = ends(&core);
    core.set_whites(Whites::Extremes).expect("its lights");
    let first_lights = ends(&core);
    for _ in 0..4 {
        core.pick_base(dense.0, dense.1).expect("the densest");
        // Twin: the densest film picked lays another picture, so the first one found again is laid anew.
        assert!((ends(&core).0.0[1] - first.0.0[1]).abs() > 0.1);
        core.set_whites(Whites::Film).unwrap();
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
        false => image::Rgb([(200 - (x + y) / 6) as u8, (50 + x / 6) as u8, (40 + y / 4) as u8]),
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
    let shown_now = |core: &crate::Core| {
        let panel = core.panel().expect("the panel");
        panel.iter().flat_map(|b| &b.controls).any(|c| matches!(c, crate::panel::Control::Slider { id, .. } if id == "stretch.red"))
    };
    assert!(!shown_now(&core), "a stretch at rest stays out of the row");
    let black = core.lock().settings().levels.red.black;
    let (laid, shown) = (spans(&core), core.render(96, false).expect("a render"));
    core.set_slider("stretch.red".into(), 0.9).expect("the stretch moved by hand");
    assert!(shown_now(&core), "the stretch moved is shown");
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
        false => image::Rgb([(200 - (x + y) / 6) as u8, (50 + x / 6) as u8, (40 + y / 4) as u8]),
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
        false => image::Rgb([(200 - (x + y) / 6) as u8, (50 + x / 6) as u8, (40 + y / 4) as u8]),
    })
    .save(&negative)
    .unwrap();
    core.open_photos(path(&apart), vec![path(&negative)]).expect("a loose negative");
    core.ask_photo(0);
    core.open_photo(0).expect("opened");
    core.pick_base(0.1, 0.5).expect("a pick");
    core.set_whites(crate::roll::Whites::Film).expect("on its film, the one choice of that build");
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

/// A RAW laid while its base was read through the camera's matrix is read in its own channels, its base where the sensor
/// sees the film: the phone asks the file its camera.
#[test]
fn a_raw_kept_on_the_matrix_comes_off_it_as_it_is_read_with_its_base() {
    use oni_settings::axis::{density_axis, graduation};
    let Some((root, core)) = roll("loose-own-channels", 0, None) else { return crate::skipped("SKIPPED the own channels: no device") };
    let path = |p: &std::path::Path| p.to_string_lossy().into_owned();
    let (scans, apart) = (root.join("dcim"), root.join("support").join("Photos"));
    std::fs::create_dir_all(&scans).unwrap();
    let raw = scans.join("R.dng");
    oni_fixtures::dng::mosaic_dng(&raw);
    core.open_photos(path(&apart), vec![path(&raw)]).expect("a single RAW");
    core.ask_photo(0);
    core.open_photo(0).expect("opened");
    core.set_film(crate::roll::Film::Colour).expect("a colour negative");
    core.pick_base(0.8, 0.8).expect("a pick");
    let today = core.lock().settings().clone();
    let r = today.roll_reference.clone().expect("the reference");
    assert!(today.camera_channels && r.camera_channels && r.base.is_some());
    // The base as the former build read it: the same film's light through the camera's matrix.
    let m = oni_decode::colour_matrix(&raw, oni_decode::Neutral::Negative).unwrap();
    let pedestal = f64::from(density_axis::pedestal(today.density_ceiling));
    let through = |read: [f32; 3]| {
        let light = read.map(|f| 10f64.powf(-f64::from(graduation::value(f, today.mode))) - pedestal);
        [0, 1, 2].map(|r| graduation::fraction(-((0..3).map(|c| m[r][c] * light[c]).sum::<f64>() + pedestal).log10() as f32, today.mode))
    };
    let base = through(r.base.unwrap());
    let sidecar = std::fs::read_dir(&apart).unwrap().map(|e| e.unwrap().path()).find(|p| path(p).ends_with("R.dng.json")).expect("its sidecar");
    let reopened = |version: i64| {
        core.lock().store.flush();
        let mut d: serde_json::Value = serde_json::from_slice(&std::fs::read(&sidecar).unwrap()).unwrap();
        d["version"] = version.into();
        let s = &mut d["settings"];
        s["cameraChannels"] = false.into();
        let kept = &mut s["rollReference"];
        (kept["cameraChannels"], kept["base"], kept["black"]) = (false.into(), serde_json::json!(base), serde_json::json!(base));
        std::fs::write(&sidecar, serde_json::to_vec(&d).unwrap()).unwrap();
        core.open_photos(path(&apart), vec![]).expect("the single photos again");
        core.ask_photo(0);
        core.open_photo(0).expect("opened again");
        core.lock().settings().clone()
    };
    let off = |s: &oni_settings::PipelineSettings| {
        let (now, was) = (s.roll_reference.as_ref().unwrap().base.unwrap(), r.base.unwrap());
        (0..3).map(|c| (now[c] - was[c]).abs()).fold(0.0, f32::max)
    };
    let read = reopened(oni_settings::migrate::chain::OWN_CHANNELS_VERSION - 1);
    assert!(read.camera_channels && off(&read) < 1e-3, "{}", off(&read));
    // Twin: the same sidecar of today's format stays as stored, on the matrix.
    let kept = reopened(oni_settings::document::VERSION);
    assert!(!kept.camera_channels && off(&kept) > 1e-3, "{}", off(&kept));
    let _ = std::fs::remove_dir_all(&root);
}
