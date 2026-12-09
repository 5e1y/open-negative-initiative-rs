//! The registry against the panel it stands in for: every slider of `oni_engine::fields` is one parameter here, with
//! the same knob, travel, readout, axis, sense, notches, rest and showing, on a negative and on a digital photo.

use oni_engine::fields::Field;
use oni_core::auto::Modes;
use oni_params::{Param, Prefs};
use oni_settings::{ConversionMode, PipelineSettings, VirtualStock};

fn photos() -> Vec<PipelineSettings> {
    let negative = PipelineSettings::rest(ConversionMode::Negative, true);
    let digital = PipelineSettings::rest(ConversionMode::Digital, true);
    let mut out = vec![negative.clone(), digital.clone()];
    for stock in VirtualStock::all().iter().take(6) {
        out.push(digital.picking(*stock));
    }
    let mut moved = negative;
    moved.gains.stops = [0.3, -0.2, 0.1];
    out.push(moved);
    out
}

fn param_of(f: Field) -> Option<&'static Param> {
    oni_params::all().iter().find(|p| p.slider().is_some_and(|k| k.knob == f.knob()))
}

/// What differs between a field and a parameter, none where they agree on every photo.
fn differences(f: Field, p: &Param) -> Vec<String> {
    let k = p.slider().expect("a slider");
    let spec = f.spec();
    let mut out = Vec::new();
    let mut differ = |what: &str, a: String, b: String| {
        if a != b {
            out.push(format!("{f:?} {what}: panel {a}, registry {b}"));
        }
    };
    differ("range", format!("{:?}", spec.range), format!("{:?}", k.range));
    differ("axis", format!("{:?}", spec.axis), format!("{:?}", k.axis));
    differ("inverted", spec.inverted.to_string(), k.inverted.to_string());
    differ("bend", format!("{:?}", spec.bend), format!("{:?}", k.bend));
    for v in [spec.range.0, spec.range.1, (spec.range.0 + spec.range.1) / 2.0, spec.range.0 * 0.37 + spec.range.1 * 0.63] {
        differ("readout", f.readout(v), k.readout(v, None));
    }
    for s in photos() {
        // The panel's showing knows no Settings: the registry shows it under one choice of them or the other.
        let shown = [false, true].into_iter().any(|enlarger| (p.shown)(&s, Prefs { enlarger, ..Prefs::default() }));
        differ("shown", f.shown_in(&s).to_string(), shown.to_string());
        differ("travel", format!("{:?}", f.travel(&s)), format!("{:?}", k.travel(&s)));
        differ("levels", format!("{:?}", f.levels(&s)), format!("{:?}", k.levels(&s)));
        for modes in [Modes::OFF, Modes::current()] {
            differ("rest", format!("{:?}", Some(f.base_under(&s, modes))), format!("{:?}", p.rest(&s, modes)));
        }
    }
    out
}

#[test]
fn every_slider_of_the_panel_is_one_parameter_that_agrees_with_it() {
    let mut found = Vec::new();
    for f in Field::ALL {
        // Cyan, Magenta and Yellow are the enlarger's reading of one knob each, the registry's filtration.
        let Some(p) = param_of(f) else {
            found.push(format!("{f:?} has no parameter"));
            continue;
        };
        found.extend(differences(f, p));
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
    let sliders = oni_params::all().iter().filter(|p| p.slider().is_some()).count();
    assert_eq!(sliders, Field::ALL.len(), "the registry holds a slider the panel lacks");
}

#[test]
fn a_parameter_set_against_another_field_is_seen_to_differ() {
    // Twin: Exposure's parameter read as Contrast's must disagree, or the comparison sees nothing.
    let p = param_of(Field::Exposure).expect("Exposure");
    assert!(!differences(Field::Contrast, p).is_empty());
}
