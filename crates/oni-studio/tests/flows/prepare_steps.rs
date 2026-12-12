//! The bar's steps of a roll prepared are one stop on Tab's walk, ← taking the film step behind the window as a press
//! on its tab does.

use crate::common::{self, Root};

#[test]
fn the_roll_s_steps_take_the_keyboard_and_left_goes_back_to_the_film_step() {
    let root = Root::new("prepare-steps");
    for (i, n) in ["A.tif", "B.tif"].iter().enumerate() {
        oni_fixtures::tiff::graded_tiff(&root.scans().join(n), 96, 64, 0.8 - 0.2 * i as f32);
    }
    let open = ["wait 2000", "prepare negative", "wait 800"];
    let walk: Vec<String> = (1..=6).flat_map(|i| ["hit tab".to_string(), "wait 200".into(), format!("state t{i}")]).collect();
    let steps: Vec<&str> = open.into_iter().chain(walk.iter().map(String::as_str)).collect();
    common::run(&root, &steps, &[]);
    let held = |n: &str| root.state(n)["keyboard"]["held"].clone();
    let tabs = (1..=6).find(|i| held(&format!("t{i}")) == "steps").expect("Tab reaches the roll's steps");

    // The next launch resumes on the window step, its draft kept.
    let mut again = vec!["wait 2500"];
    again.extend(std::iter::repeat_n("hit tab", tabs).chain(["wait 300", "state held", "stroke left", "wait 600", "state left"]));
    common::run(&root, &again, &[]);
    let (before, after) = (root.state("held"), root.state("left"));
    assert!(before["window_step"] == true && before["keyboard"]["held"] == "steps", "the steps hold the keyboard on the window: {}", before["keyboard"]);
    assert_eq!(after["window_step"], false, "← goes back to the film step\n{}", root.said());
}
