use super::*;
use oni_settings::ConversionMode;

#[test]
fn every_parameter_has_its_own_key() {
    let mut ids: Vec<&str> = all().iter().map(|p| p.id).collect();
    let n = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), n, "a key named twice");
    // Twin: the same list with one key doubled would fail.
    let mut doubled: Vec<&str> = all().iter().map(|p| p.id).chain(std::iter::once(all()[0].id)).collect();
    doubled.sort();
    doubled.dedup();
    assert_ne!(doubled.len(), n + 1);
}

#[test]
fn every_slider_rests_inside_its_travel() {
    let s = PipelineSettings::rest(ConversionMode::default(), true);
    for p in all() {
        let (Some(k), Some(rest)) = (p.slider(), p.rest(&s, Modes::OFF)) else { continue };
        let (low, high) = k.travel(&s);
        assert!(rest >= low - 1e-6 && rest <= high + 1e-6, "{} rests at {rest} outside {low}..{high}", p.id);
    }
}

#[test]
fn a_track_lays_back_the_value_it_shows() {
    let s = PipelineSettings::rest(ConversionMode::default(), true);
    for p in all() {
        let Some(k) = p.slider().filter(|k| k.levels(&s).is_none()) else { continue };
        let v = k.knob.get(&s);
        let back = k.at(&s, k.position(&s, v));
        assert!((back - v).abs() < 1e-4, "{} laid {v} back as {back}", p.id);
    }
    // Twin: an inverted track read as an upright one lands elsewhere.
    let black = get("lighting.black").and_then(Param::slider).expect("Black point");
    let s2 = black.knob.set(&s, 0.1);
    assert!((black.at(&s2, 1.0 - black.position(&s2, 0.1)) - 0.1).abs() > 1e-3);
}

/// Eyes that see one balance kept for every photo, or none.
struct Held(Option<oni_core::balance::Outcome>);

impl Eyes for Held {
    fn balance(&self, _: &str, _: &PipelineSettings) -> Option<oni_core::balance::Outcome> {
        self.0.clone()
    }

    fn kept_balance(&self, _: &str, _: &PipelineSettings) -> Option<oni_core::balance::Outcome> {
        self.0.clone()
    }

    fn white_point(&self, _: &str, _: &PipelineSettings) -> Option<f32> {
        None
    }

    fn base(&self, _: &str, _: &PipelineSettings, _: oni_settings::cg::Point, _: f64) -> Option<[f32; 3]> {
        None
    }
}

#[test]
fn a_photo_never_balanced_opens_on_settings_choice_laid_by_that_choice_alone() {
    use oni_core::balance::{Auto, Outcome};
    Modes { white: false, balance: Some(Auto::Soft) }.make_current();
    let s = PipelineSettings::rest(ConversionMode::Negative, true);
    let read = Held(Some(Outcome { reference: None, filters: [0.2, 0.0, -0.3] }));
    let balances: Vec<&dyn Automation> = automations().filter(|a| a.id().starts_with("balance.")).collect();
    assert_eq!(balances.len(), 5);
    let laid: Vec<(&str, PipelineSettings)> = balances
        .iter()
        .filter_map(|a| match a.opening(&read, "photo", &s) {
            Opening::Lays(next) => Some((a.id(), next)),
            _ => None,
        })
        .collect();
    assert_eq!(laid.len(), 1, "one choice opens the photo");
    assert_eq!(laid[0].0, "balance.soft");
    assert_eq!(laid[0].1.auto_balance_mode(), Some(Auto::Soft));
    assert_ne!(laid[0].1.print.filters(), [0.0; 3], "the reading kept is laid");
    let soft = balances.iter().find(|a| a.id() == "balance.soft").expect("Soft");
    assert_eq!(soft.opening(&Held(None), "photo", &s), Opening::Reads, "nothing kept: it waits on a reading");
    // Twin: a photo the hand balanced opens as it is kept.
    let mut hand = s.clone();
    hand.print.set_filters([0.1, 0.0, 0.0]);
    assert!(balances.iter().all(|a| a.opening(&read, "photo", &hand) == Opening::Stays));
}
