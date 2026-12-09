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
