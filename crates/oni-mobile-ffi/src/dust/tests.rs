use super::*;
use std::path::Path;

const SIDE: (u32, u32) = (900, 600);

/// A single negative on an even ground with a flake at `flake` and, where asked, spokes like it around, opened and answered.
fn opened(name: &str, flake: (u32, u32)) -> Option<(std::path::PathBuf, std::sync::Arc<Core>)> {
    let (root, core) = crate::roll::tests::roll(name, 0, None)?;
    let path = |p: &Path| p.to_string_lossy().into_owned();
    let negative = root.join("dcim").join("D.png");
    std::fs::create_dir_all(negative.parent().unwrap()).unwrap();
    image::RgbImage::from_fn(SIDE.0, SIDE.1, |x, y| {
        let grain = ((x * 7919 + y * 104_729) % 7) as u8;
        match x.abs_diff(flake.0).pow(2) + y.abs_diff(flake.1).pow(2) <= 16 {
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

#[test]
fn a_tap_near_a_flake_takes_it_away_and_one_on_its_place_gives_it_back() {
    let flake = (450, 200);
    let Some((root, core)) = opened("dust-tap", flake) else { return crate::skipped("SKIPPED the dust's tap: no device") };
    let place = |dx: f64| ((f64::from(flake.0) + dx) / f64::from(SIDE.0), f64::from(flake.1) / f64::from(SIDE.1));
    let (on, beside) = shows(&core, flake);
    assert!(on - beside > 40, "the flake prints white: {on} beside {beside}");
    let (x, y) = place(20.0);
    let touched = core.touch_dust(x, y, 0.05, 0.02).expect("touched");
    assert!(!touched.restored && laid(&core) >= 1);
    core.await_healed();
    let (on, beside) = shows(&core, flake);
    assert!((on - beside).abs() < 20, "healed: {on} beside {beside}");
    let dust = core.dust().expect("the dust");
    assert!(dust.found.is_none() && dust.laid.len() == 1, "{dust:?}");
    let ring = dust.laid[0];
    assert!((ring.x + ring.width / 2.0 - place(0.0).0).abs() < 0.01, "{ring:?} on the flake, not under the finger");
    // On the corrected place, the flake comes back, and one step of the undo takes it away again.
    let (x, y) = place(0.0);
    assert!(core.touch_dust(x, y, 0.05, 0.02).expect("touched").restored);
    assert_eq!(laid(&core), 0);
    core.undo();
    assert!(laid(&core) >= 1);
    // Twin: far from it, where nothing stands, a dot of the brush is healed under the finger alone.
    let before = laid(&core);
    core.touch_dust(0.2, 0.8, 0.02, 0.01).expect("touched");
    let c = core.lock().settings().corrections.last().cloned().unwrap();
    assert_eq!(laid(&core), before + 1);
    assert!((c.stroke[0].x - 0.2).abs() < 1e-6 && (c.radius - 9.0).abs() < 1e-6, "{c:?}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_dust_found_goes_in_one_step_and_a_stroke_heals_what_it_covers() {
    let flake = (300, 300);
    let Some((root, core)) = opened("dust-all", flake) else { return crate::skipped("SKIPPED the dust found: no device") };
    let found = core.find_dust().expect("read").found.expect("found");
    assert_eq!(found.len(), 1, "{found:?}");
    core.remove_dust().expect("removed");
    let dust = core.dust().expect("the dust");
    assert_eq!((dust.found.map(|f| f.len()), dust.laid.len()), (Some(0), 1));
    core.undo();
    assert_eq!(core.dust().unwrap().found.map(|f| f.len()), Some(1), "one step brings it back");
    // A stroke along it, long enough to be cut in parts, is one step and one ring.
    core.paint_dust(vec![0.25, 0.5, 0.33, 0.5, 0.45, 0.5], 0.01).expect("painted");
    assert!(laid(&core) > 1);
    let dust = core.dust().unwrap();
    assert_eq!((dust.found.map(|f| f.len()), dust.laid.len()), (Some(0), 1), "the stroke covers the flake");
    core.undo();
    assert_eq!(laid(&core), 0);
    // Twin: a stroke elsewhere leaves the flake found.
    core.paint_dust(vec![0.7, 0.2, 0.75, 0.2], 0.01).expect("painted");
    assert_eq!(core.dust().unwrap().found.map(|f| f.len()), Some(1));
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
