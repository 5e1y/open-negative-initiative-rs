//! A roll whose scans were exposed apart: evened out as it is prepared, never behind the hand's back.

use super::*;
use oni_fixtures::dng::exposed_dng;

#[test]
fn a_roll_is_evened_out_as_it_is_prepared_and_one_prepared_before_stays_as_it_was() {
    let Some((root, core)) = roll("exposures", 0, None) else { return crate::skipped("SKIPPED the exposures: no device") };
    let folder = root.join("roll");
    let shot = |i: usize, shutter| exposed_dng(&folder.join(format!("D{i}.dng")), shutter, 100);
    let open = || core.open_roll(folder.to_string_lossy().into_owned()).expect("the roll");
    let stops = |n: usize| -> Vec<f32> { (0..n).map(|i| kept(&core.path_of(i as u32).expect("a photo")).capture_stops).collect() };
    let near = |read: Vec<f32>, expected: &[f32]| assert!(read.iter().zip(expected).all(|(a, b)| (a - b).abs() < 1e-4), "{read:?} for {expected:?}");
    for (i, shutter) in [200, 200, 100].into_iter().enumerate() {
        shot(i, shutter);
    }
    open();
    core.prepare_generic("kodak-gold200".into()).expect("a roll on its film");
    near(stops(3), &[0.0, 0.0, 1.0]);
    // A photo added later is evened out with the roll it joins.
    shot(3, 50);
    open();
    core.ask_photo(3);
    core.measure_photo(3).expect("a photo joined");
    core.flush();
    near(stops(4), &[0.0, 0.0, 1.0, 2.0]);
    // The roll as a build that read no exposure left it: opened, walked and measured, it keeps what it stands on.
    core.open_roll(folder.to_string_lossy().into_owned()).expect("closed first");
    for i in 0..4 {
        let path = core.path_of(i).expect("a photo");
        oni_settings::sidecar::update(Path::new(&path), true, |s| PipelineSettings { capture_stops: 0.0, ..s.clone() }).expect("an earlier build's");
    }
    open();
    for i in 0..4 {
        core.ask_photo(i);
        core.open_photo(i).expect("a prepared photo");
    }
    assert!(!core.skip_base().expect("its base").base_laid, "skipped, no black was read on bare film");
    let _ = core.measure_roll(Whites::Extremes);
    core.behind.idle();
    core.flush();
    assert_eq!(stops(4), [0.0; 4]);
    // Twin: prepared again on the hand's word, it is evened out.
    core.prepare_generic("kodak-gold200".into()).expect("prepared again");
    near(stops(4), &[0.0, 0.0, 1.0, 2.0]);
    let _ = std::fs::remove_dir_all(&root);
}
