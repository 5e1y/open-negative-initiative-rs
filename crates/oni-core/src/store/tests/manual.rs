//! The Auto White Balance choice a photo shows: the one pressed, none once a hand moves Temperature, Tint or a C, M or Y
//! filter, the choice back with the undo; Exposure leaves it.

use super::*;
use crate::balance::{Auto, Outcome, Strategy};
use crate::knob::Channel;

#[test]
fn a_hand_on_the_filters_shows_no_choice_and_the_undo_brings_it_back() {
    let (mut store, dir) = fresh("manual");
    let frame = store.path().unwrap().to_string();
    let measure = |_: &str, _: &PipelineSettings| Some(Outcome { reference: None, filters: [0.3, -0.05, -0.25] });
    assert_eq!(store.auto_balance(std::slice::from_ref(&frame), Strategy::Each, Auto::Warm, &measure), None);
    assert_eq!(store.settings().auto_balance_mode(), Some(Auto::Warm));
    store.apply_at(Command::Step { knob: Knob::Exposure, by: 0.3 }, 20.0);
    assert_eq!(store.settings().auto_balance_mode(), Some(Auto::Warm), "Exposure leaves the choice");
    for (i, knob) in [Knob::Temperature, Knob::Tint, Knob::Filtration(Channel::Red)].into_iter().enumerate() {
        store.apply_at(Command::Step { knob, by: 0.1 }, 30.0 + 10.0 * i as f64);
        assert_eq!((store.settings().auto_balance_mode(), store.settings().balance_mode), (None, None), "{knob:?} shows no choice");
        // Twin: undone, the choice is back.
        store.undo();
        assert_eq!(store.settings().auto_balance_mode(), Some(Auto::Warm), "{knob:?} undone");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
