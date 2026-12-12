use super::*;
use crate::fields::declared_names;
use oni_settings::ConversionMode;

#[test]
fn every_field_is_a_rows_or_excluded_and_never_both() {
    let covered: BTreeSet<&str> = all().iter().flat_map(|r| r.covers.iter().copied()).collect();
    let excluded: BTreeSet<&str> = EXCLUDED.iter().map(|(f, _)| *f).collect();
    let declared: BTreeSet<&str> = declared_names().iter().copied().collect();
    assert!(covered.is_disjoint(&excluded));
    assert_eq!(covered.union(&excluded).copied().collect::<BTreeSet<_>>(), declared);
    // Twin: dropping one excluded field leaves the union short of the struct.
    let short: BTreeSet<&str> = excluded.iter().copied().filter(|f| *f != "passOf").collect();
    assert_ne!(covered.union(&short).copied().collect::<BTreeSet<_>>(), declared);
}

#[test]
fn a_row_carries_its_field_and_a_slider_carries_only_its_value() {
    let mut donor = PipelineSettings::default();
    donor.gains.stops = [0.4, -0.2, 0.1];
    donor.sharpen.amount = 2.0;
    let target = PipelineSettings::default();
    let rows = BTreeSet::from(["gains".to_string()]);
    assert_eq!(apply(&rows, &donor, &target).gains, donor.gains);
    assert_eq!(apply(&rows, &donor, &target).sharpen, target.sharpen);
    let one = BTreeSet::from(["gains.green".to_string()]);
    assert_eq!(apply(&one, &donor, &target).gains.stops, [0.0, -0.2, 0.0]);
    // Twin: a name no row or slider owns carries nothing.
    let none = BTreeSet::from(["geometry".to_string()]);
    assert_eq!(apply(&none, &donor, &target), target);
}

#[test]
fn lighting_leaves_the_filters_and_color_carries_them() {
    let mut donor = PipelineSettings::default();
    donor.print.exposure = 0.9;
    donor.print.red.exposure = 0.3;
    let target = PipelineSettings::default();
    let lit = apply(&BTreeSet::from(["levelsGlobal".to_string()]), &donor, &target);
    assert_eq!((lit.print.exposure, lit.print.red.exposure), (0.9, 0.0));
    let coloured = apply(&BTreeSet::from(["curves".to_string()]), &donor, &target);
    assert_eq!((coloured.print.exposure, coloured.print.red.exposure), (target.print.exposure, 0.3));
}

#[test]
fn the_reset_keeps_the_framing_flat_field_and_dye_set() {
    let mut s = PipelineSettings::rest(ConversionMode::Negative, true);
    s.geometry.angle = 2.5;
    s.geometry.crop = oni_settings::cg::Rect::new(0.1, 0.1, 0.8, 0.8);
    s.geometry.measure_window = Some(oni_settings::cg::Rect::new(0.2, 0.2, 0.5, 0.5));
    s.flat_field.amount = 0.4;
    s.dye_set = oni_settings::DyeSet::of("fujifilm-c200");
    s.print.exposure = 0.2;
    s.sharpen.amount = 2.5;
    let blank = reset_blank(&s);
    assert_eq!(blank.geometry, s.geometry, "the crop, the straightening and the window kept");
    assert_eq!(blank.flat_field.amount, 0.4);
    assert_eq!(blank.dye_set, s.dye_set);
    // Twin: the look goes back to rest, so the check sees a reset that kept too much.
    let rest = PipelineSettings::rest(ConversionMode::Negative, true);
    assert_eq!((blank.print.exposure, blank.sharpen), (rest.print.exposure, rest.sharpen));
    assert_ne!(blank, s);
    // The conversion stays: a slide read as a negative is reset as one.
    let mut slide = PipelineSettings::rest(ConversionMode::Negative, true);
    slide.inverted_source = true;
    let back = reset_blank(&slide);
    assert!(back.inverted_source && back.mode == ConversionMode::Negative, "the conversion kept");
}

/// A slide's gains-only measure stands on no reference: its measured gains are its rest and a reset lands there.
#[test]
fn the_reset_lands_a_slide_back_on_its_measured_gains() {
    let mut slide = PipelineSettings::rest(ConversionMode::Positive, true);
    slide.measured_gains = Some([-0.3, 0.0, 0.4]);
    slide.gains.stops = [-0.1, 0.0, 0.6];
    slide.print.exposure = 0.6;
    let blank = reset_blank(&slide);
    assert_eq!(blank.gains.stops, [-0.3, 0.0, 0.4], "the hand's move gone, the measure kept");
    assert_eq!(blank.print.exposure, PipelineSettings::rest(ConversionMode::Positive, true).print.exposure, "the look reset");
    assert_eq!(unconverted(&slide).gains.stops, [0.0; 3], "reset to default forgets the measure");
    // Twin: a slide never measured has no gains to land on but rest.
    let mut bare = slide.clone();
    bare.measured_gains = None;
    assert_eq!(reset_blank(&bare).gains.stops, [0.0; 3]);
}

/// A slide is reset onto ONI Flat whatever paper it was printed on; twin, a negative onto ONI Default.
#[test]
fn the_reset_lays_a_slide_on_oni_flat() {
    let endura = Some(oni_settings::PaperStock::of("kodak-endura-premier"));
    let on_endura = |mode| PipelineSettings { print_paper: endura, ..PipelineSettings::rest(mode, true) };
    assert_eq!(reset_blank(&on_endura(ConversionMode::Positive)).print_paper, None);
    assert_eq!(reset_blank(&on_endura(ConversionMode::Negative)).print_paper, Some(oni_settings::PaperStock::ONI_DEFAULT));
}

#[test]
fn the_mask_pasted_brings_the_mask_its_switch_keeps() {
    use oni_settings::frame::FlatFieldMask;
    let mut donor = PipelineSettings::default();
    donor.flat_field.kept = Some(FlatFieldMask::ValoiEasy35V1);
    let target = PipelineSettings::default();
    let mask = apply(&BTreeSet::from(["flatField.mask".to_string()]), &donor, &target);
    assert_eq!(mask.flat_field.kept, Some(FlatFieldMask::ValoiEasy35V1), "the photo pasted on lays the same mask once on");
    // Twin: the amount's slider carries its value alone, so the check sees a paste that leaves the kept mask.
    let amount = apply(&BTreeSet::from(["flatField.amount".to_string()]), &donor, &target);
    assert_eq!(amount.flat_field.kept, None);
}

#[test]
fn changed_names_the_rows_off_rest() {
    let mut s = PipelineSettings::rest(ConversionMode::Negative, false);
    assert!(changed(&s).is_empty());
    s.texture.amount = 0.5;
    assert_eq!(changed(&s), BTreeSet::from(["texture"]));
}

#[test]
fn a_version_lays_its_look_and_framing_on_the_photos_own_facts_as_they_stand() {
    let mut kept = PipelineSettings::default();
    (kept.print.exposure, kept.geometry.angle, kept.manual_order, kept.capture_stops) = (0.8, 2.0, Some(1.0), 0.5);
    let mut live = PipelineSettings::default();
    (live.manual_order, live.capture_stops, live.pass_of) = (Some(4.0), -0.3, Some("A.NEF".into()));
    let laid = version_on(&kept, &live);
    assert_eq!((laid.print.exposure, laid.geometry), (0.8, kept.geometry), "the look and the framing laid");
    assert_eq!((laid.manual_order, laid.capture_stops, laid.pass_of.clone()), (Some(4.0), -0.3, Some("A.NEF".into())), "the facts kept");
    // Twin: the version whole would move the photo among its siblings and off its pass.
    assert_ne!((kept.manual_order, kept.pass_of), (laid.manual_order, laid.pass_of));
}
