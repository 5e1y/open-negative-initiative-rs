//! What a photo's own controls, a step walked back and a reading of the roll lay on each photo of it.

use super::*;
use oni_settings::frame::{FlatFieldMask, RollReference};

fn all(core: &Core) -> Vec<PipelineSettings> {
    core.lock().store.flush();
    (0..core.lock().photos.len() as u32).map(|i| kept(&core.path_of(i).expect("a photo"))).collect()
}

fn references(core: &Core) -> Vec<RollReference> {
    all(core).into_iter().map(|s| s.roll_reference.expect("on the roll")).collect()
}

fn go(core: &Core, i: u32) -> Photo {
    core.ask_photo(i);
    core.open_photo(i).expect("a prepared photo")
}

/// A colour roll laid with no frame read, photo 1 open on it.
fn laid(name: &str) -> Option<(PathBuf, Arc<Core>)> {
    let (root, core) = negatives(name)?;
    core.prepare_generic("kodak-portra400".into()).expect("a roll laid");
    go(&core, 1);
    Some((root, core))
}

/// A channel's gain, its stretch and the measuring window are their photo's own: moved on one, the others stay as they were.
#[test]
fn a_photo_s_own_channel_moves_no_other_photo() {
    let Some((root, core)) = laid("own-channel") else { return crate::skipped("SKIPPED a photo's own channel: no device") };
    core.pick_base(0.05, 0.05).expect("a pick");
    core.behind.idle();
    let slider = |id: &'static str| Box::new(move |c: &Core| _ = c.set_slider(id.into(), 0.6).expect("a slider")) as Box<dyn Fn(&Core)>;
    let window = Box::new(|c: &Core| _ = c.set_window(Window { x: 0.3, y: 0.2, width: 0.4, height: 0.4 }).expect("a window"));
    let mut moved_others = Vec::new();
    for (name, moved) in [("gain", slider("filtration.red")), ("stretch", slider("stretch.green")), ("window", window)] {
        let before = all(&core);
        moved(&core);
        let after = all(&core);
        assert_ne!(after[1], before[1], "{name}");
        if (&after[0], &after[2]) != (&before[0], &before[2]) {
            moved_others.push(name);
        }
        core.undo();
    }
    assert!(moved_others.is_empty(), "{moved_others:?}");
    // Twin: what the panel says is the roll's still reaches every photo of it.
    let was = all(&core);
    core.lock().store.apply(oni_core::command::Command::Each(oni_core::command::Each::new(|_, s| PipelineSettings { density_ceiling: s.density_ceiling + 0.5, ..s.clone() })));
    assert!(all(&core).iter().zip(&was).all(|(a, b)| a.density_ceiling == b.density_ceiling + 0.5));
    let _ = std::fs::remove_dir_all(&root);
}

/// A step of the roll taken back and laid again leaves the photo open meanwhile on what it read of itself.
#[test]
fn a_step_walked_over_the_open_photo_leaves_it_read() {
    let Some((root, core)) = laid("walked") else { return crate::skipped("SKIPPED the step walked: no device") };
    core.pick_base(0.05, 0.05).expect("a pick");
    core.behind.idle();
    let path = core.path_of(2).expect("a photo");
    // The photo as the pick left it, before the reading behind the hand.
    let unread = |s: &PipelineSettings| {
        let r = s.roll_reference.clone().unwrap();
        oni_core::balance::carried(&oni_settings::span::placed(RollReference { own: None, ..r }), s)
    };
    go(&core, 2);
    let shown = core.lock().settings().clone();
    core.undo();
    core.redo();
    let walked = core.lock().settings().clone();
    assert_eq!((&walked.roll_reference, &walked.levels, walked.geometry.measure_window), (&shown.roll_reference, &shown.levels, shown.geometry.measure_window));
    // Twin: unread, the photo stands on other whites.
    assert_ne!(unread(&shown).levels, shown.levels, "{path}");
    let _ = std::fs::remove_dir_all(&root);
}

/// A roll prepared again with no flat-field named stands on none, whatever its photos were corrected by.
#[test]
fn a_flat_field_taken_off_is_off_every_photo_prepared_again() {
    let Some((root, core)) = negatives("flat-off") else { return crate::skipped("SKIPPED the flat-field taken off: no device") };
    let flat = root.join("flat.png");
    image::RgbImage::from_fn(300, 200, |x, y| image::Rgb([(240 - x / 5) as u8, (240 - y / 5) as u8, 230])).save(&flat).unwrap();
    let masks = || all(&core).iter().map(|s| s.flat_field.mask).collect::<Vec<_>>();
    core.set_flat(Some(flat.to_string_lossy().into_owned())).expect("a flat-field");
    core.prepare_generic("kodak-portra400".into()).expect("a roll laid");
    assert_eq!(masks(), [FlatFieldMask::Custom; 3]);
    core.set_flat(None).expect("none");
    assert_eq!(core.prepared_on(0, Film::Colour).expect("a photo").1.flat_field.mask, FlatFieldMask::None, "the step's own picture");
    core.prepare_generic("kodak-portra400".into()).expect("laid again");
    assert_eq!(masks(), [FlatFieldMask::None; 3]);
    let _ = std::fs::remove_dir_all(&root);
}
