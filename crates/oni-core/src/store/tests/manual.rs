//! The Auto White Balance choice a photo shows: the one picked, Manual once a hand moves Temperature, Tint or a C, M or Y
//! filter, the choice back with the undo; Balance strength and Exposure leave it, and picking Manual moves no value.

use super::*;
use crate::balance::{Auto, Outcome, Strategy};
use crate::command::Each;
use crate::knob::Channel;

#[test]
fn a_hand_on_the_filters_shows_manual_and_the_undo_brings_the_choice_back() {
    let (mut store, dir) = fresh("manual");
    let frame = store.path().unwrap().to_string();
    let measure = |_: &str, _: &PipelineSettings| Some(Outcome { reference: None, filters: [0.3, -0.05, -0.25] });
    assert_eq!(store.auto_balance(std::slice::from_ref(&frame), Strategy::Each, Some(Auto::Warm), &measure), None);
    assert_eq!(store.settings().auto_balance_mode(), Some(Auto::Warm));
    store.apply_at(Command::Set { knob: Knob::BalanceStrength, value: 0.7 }, 10.0);
    store.apply_at(Command::Step { knob: Knob::Exposure, by: 0.3 }, 20.0);
    assert_eq!(store.settings().auto_balance_mode(), Some(Auto::Warm), "Strength and Exposure leave the choice");
    for (i, knob) in [Knob::Temperature, Knob::Tint, Knob::Filtration(Channel::Red)].into_iter().enumerate() {
        store.apply_at(Command::Step { knob, by: 0.1 }, 30.0 + 10.0 * i as f64);
        assert_eq!((store.settings().auto_balance_mode(), store.settings().balance_mode), (None, None), "{knob:?} shows Manual");
        // Twin: undone, the choice is back.
        store.undo();
        assert_eq!(store.settings().auto_balance_mode(), Some(Auto::Warm), "{knob:?} undone");
    }
    let before = store.settings().print.filters();
    store.apply_at(Command::Each(Each::new(|s| PipelineSettings { balance_mode: None, ..s.clone() })), 80.0);
    assert_eq!((store.settings().auto_balance_mode(), store.settings().print.filters()), (None, before), "Manual moves no value");
    let _ = std::fs::remove_dir_all(&dir);
}
