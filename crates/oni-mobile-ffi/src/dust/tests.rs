use super::*;
use std::path::Path;

const SIDE: (u32, u32) = (900, 600);

/// A single negative on an even ground with a flake at `flake`, opened and answered.
fn opened(name: &str, flake: (u32, u32)) -> Option<(std::path::PathBuf, std::sync::Arc<Core>)> {
    strewn(name, &[flake])
}

fn strewn(name: &str, flakes: &[(u32, u32)]) -> Option<(std::path::PathBuf, std::sync::Arc<Core>)> {
    let (root, core) = crate::roll::tests::roll(name, 0, None)?;
    let path = |p: &Path| p.to_string_lossy().into_owned();
    let negative = root.join("dcim").join("D.png");
    std::fs::create_dir_all(negative.parent().unwrap()).unwrap();
    image::RgbImage::from_fn(SIDE.0, SIDE.1, |x, y| {
        let grain = ((x * 7919 + y * 104_729) % 7) as u8;
        match flakes.iter().any(|f| x.abs_diff(f.0).pow(2) + y.abs_diff(f.1).pow(2) <= 16) {
            true => image::Rgb([4, 3, 2]),
            false => image::Rgb([(190 - x / 12) as u8 + grain, (120 - x / 16) as u8 + grain, (80 - x / 24) as u8 + grain]),
        }
    })
    .save(&negative)
    .unwrap();
    core.open_photos(path(&root.join("support").join("Photos")), vec![path(&negative)]).expect("a loose negative");
    core.ask_photo(0);
    core.open_photo(0).expect("opened");
    core.skip_base().expect("skipped");
    Some((root, core))
}

fn laid(core: &Core) -> usize {
    core.lock().settings().corrections.len()
}

/// The red channel's code the photo shows over the flake, and beside it.
fn shows(core: &Core, flake: (u32, u32)) -> (i32, i32) {
    let p = core.render(SIDE.0, false).expect("rendered");
    let at = |x: u32, y: u32| i32::from(p.rgba[((y * p.height / SIDE.1 * p.width + x * p.width / SIDE.0) * 4) as usize]);
    (at(flake.0, flake.1), at(flake.0 + 30, flake.1))
}

impl Core {
    /// Whether defect `id` would be healed at once if it were taken away.
    fn ready(&self, id: &str) -> bool {
        let open = Open::of(&mut self.lock()).expect("open");
        let known = self.known_on(&open).1;
        known.iter().filter(|k| k.id() == id).all(|k| self.screens.settled(&open.settings, &k.parts))
    }
}

/// How many defects stand there, and how many are gone.
fn count(core: &Core) -> (usize, usize) {
    let spots = core.dust().expect("the dust").spots;
    (spots.iter().filter(|s| !s.gone).count(), spots.iter().filter(|s| s.gone).count())
}

#[test]
fn a_tap_near_a_flake_takes_it_away_and_one_where_nothing_stands_heals_nothing() {
    let flake = (450, 200);
    let Some((root, core)) = opened("dust-tap", flake) else { return crate::skipped("SKIPPED the dust's tap: no device") };
    let place = |dx: f64| ((f64::from(flake.0) + dx) / f64::from(SIDE.0), f64::from(flake.1) / f64::from(SIDE.1));
    let (on, beside) = shows(&core, flake);
    assert!(on - beside > 40, "the flake prints white: {on} beside {beside}");
    let (x, y) = place(20.0);
    let touched = core.touch_dust(x, y, 0.05).expect("touched");
    let spot = touched.spot.expect("the flake");
    assert!(touched.taken && spot.gone && laid(&core) >= 1);
    core.await_healed();
    let (on, beside) = shows(&core, flake);
    assert!((on - beside).abs() < 20, "healed: {on} beside {beside}");
    let dust = core.dust().expect("the dust");
    assert!(!dust.searched && dust.spots.len() == 1 && dust.spots[0].healed && dust.spots[0].id == spot.id, "{dust:?}");
    let ring = &dust.spots[0].at;
    assert!((ring.x + ring.width / 2.0 - place(0.0).0).abs() < 0.01, "{ring:?} on the flake, not under the finger");
    // On its place or near it, the defect gone is told and nothing more is healed.
    for dx in [0.0, 20.0] {
        let (x, y) = place(dx);
        let again = core.touch_dust(x, y, 0.05).expect("touched");
        assert!(!again.taken && again.spot.is_some_and(|s| s.id == spot.id && s.gone), "{dx} off it");
    }
    let before = laid(&core);
    let nothing = core.touch_dust(0.2, 0.8, 0.02).expect("touched");
    assert!(!nothing.taken && nothing.spot.is_none() && laid(&core) == before);
    // Twin: a stroke there heals what it covers, seen or not.
    assert!(core.paint_dust(vec![0.2, 0.8, 0.22, 0.8], 0.01).expect("painted").taken && laid(&core) > before);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_dust_agreed_to_goes_in_one_step_and_each_defect_comes_back_alone() {
    let flakes = [(140, 180), (330, 300), (540, 420)];
    let Some((root, core)) = strewn("dust-all", &flakes) else { return crate::skipped("SKIPPED the dust found: no device") };
    assert!(core.dust_search().is_none());
    let dust = core.find_dust().expect("read");
    assert!(dust.searched && core.dust_search().is_none());
    let ids: Vec<String> = dust.spots.iter().map(|s| s.id.clone()).collect();
    assert_eq!((ids.len(), count(&core)), (3, (3, 0)), "{dust:?}");
    assert!(dust.spots.is_sorted_by(|a, b| a.at.x < b.at.x), "the photo's left first");
    // The middle one left out by the hand stays.
    core.remove_dust(vec![ids[0].clone(), ids[2].clone()]).expect("removed");
    core.await_healed();
    let dust = core.dust().unwrap();
    assert_eq!(dust.spots.iter().map(|s| (s.id.clone(), s.gone, s.healed)).collect::<Vec<_>>(), vec![(ids[0].clone(), true, true), (ids[1].clone(), false, false), (ids[2].clone(), true, true)]);
    let contrast = |at: (u32, u32)| { let (on, beside) = shows(&core, at); on - beside };
    assert!(contrast(flakes[0]).abs() < 20 && contrast(flakes[1]) > 40, "{} {}", contrast(flakes[0]), contrast(flakes[1]));
    // One given back, then taken again, each a step, keeps its place and its name.
    core.restore_dust(ids[0].clone()).expect("given back");
    assert_eq!((core.dust().unwrap().spots[0].clone().id, count(&core)), (ids[0].clone(), (2, 1)));
    core.undo();
    assert_eq!(count(&core), (1, 2));
    core.undo();
    assert_eq!(count(&core), (3, 0), "one step brings back what one took");
    // A long stroke cut in parts is one step and one defect, which takes in the flake it covers.
    core.paint_dust(vec![0.25, 0.5, 0.33, 0.5, 0.45, 0.5], 0.01).expect("painted");
    assert!(laid(&core) > 1);
    assert_eq!(count(&core), (2, 1));
    let stroke = core.dust().unwrap().spots.last().unwrap().id.clone();
    // Given back it stays known, off the photo, beside the flake it had covered.
    core.restore_dust(stroke.clone()).expect("given back");
    assert!(laid(&core) == 0 && count(&core) == (4, 0) && core.dust().unwrap().spots.iter().any(|s| s.id == stroke));
    // Twin: a stroke undone was never laid, and is no defect.
    let known = core.dust().unwrap().spots.len();
    core.paint_dust(vec![0.7, 0.8, 0.75, 0.8], 0.01).expect("painted");
    assert_eq!(core.dust().unwrap().spots.len(), known + 1);
    core.undo();
    assert_eq!(core.dust().unwrap().spots.len(), known);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_defect_is_seen_close_as_scanned_even_once_gone_and_its_patch_waits_ahead() {
    let flake = (300, 300);
    let Some((root, core)) = opened("dust-close", flake) else { return crate::skipped("SKIPPED the dust seen close: no device") };
    let spot = core.find_dust().expect("read").spots.remove(0);
    let bright = |core: &Core| {
        let seen = core.spot_picture(spot.id.clone(), 96).expect("read").expect("a picture");
        let red = |x: usize, y: usize| i32::from(seen.picture.rgba[(y * 96 + x) * 4]);
        assert!(seen.at.x < spot.at.x && seen.at.x + seen.at.width > spot.at.x + spot.at.width, "{:?} round {:?}", seen.at, spot.at);
        (red(48, 48) - red(6, 6), seen.picture.rgba)
    };
    let (there, picture) = bright(&core);
    assert!(there > 40, "the flake at its centre: {there}");
    // Its patch is made while the hand looks: agreed to, it is healed at once.
    let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !core.ready(&spot.id) && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    core.remove_dust(vec![spot.id.clone()]).expect("removed");
    assert!(core.dust().unwrap().spots[0].healed, "made ahead");
    assert_eq!(bright(&core).1, picture, "seen as it was scanned");
    assert!(core.spot_picture("none".into(), 96).expect("read").is_none());
    // Twin: a stroke no search saw waits for its patch.
    core.leave_dust();
    let painted = core.paint_dust(vec![0.7, 0.2, 0.8, 0.2], 0.01).expect("painted").spot.unwrap();
    assert!(!painted.healed);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn each_touch_is_a_step_of_its_own_however_soon_it_follows_another() {
    let Some((root, core)) = opened("dust-steps", (450, 200)) else { return crate::skipped("SKIPPED the dust's steps: no device") };
    let paint = |y: f64| core.paint_dust(vec![0.6, y, 0.65, y], 0.01).expect("painted");
    paint(0.6);
    let one = laid(&core);
    paint(0.8);
    assert!(laid(&core) > one);
    core.undo();
    assert_eq!(laid(&core), one, "the last stroke alone goes");
    core.undo();
    assert_eq!(laid(&core), 0);
    // Twin: the same two laid as a setting's notches are one step.
    for x in [0.3, 0.7] {
        let mut st = core.lock();
        let mut next = st.settings().clone();
        next.corrections.push(Correction::new(vec![Point { x, y: 0.5 }, Point { x: x + 0.01, y: 0.5 }]));
        st.store.apply(Command::Write(Box::new(next)));
    }
    core.undo();
    assert_eq!(laid(&core), 0, "notches close in time go together");
    let _ = std::fs::remove_dir_all(&root);
}
