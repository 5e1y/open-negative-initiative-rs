use super::*;
use crate::fields::FieldSet;

#[test]
fn a_knob_writes_its_own_field_and_holds_its_range() {
    let s = PipelineSettings::default();
    for knob in [Knob::Exposure, Knob::Gain(Channel::Blue), Knob::SharpenAmount, Knob::Angle, Knob::Chrome] {
        let moved = knob.set(&s, knob.get(&s) + 0.25);
        let fields: Vec<Field> = FieldSet::between(&s, &moved).iter().collect();
        assert_eq!(fields, vec![knob.field()], "{knob:?}");
    }
    assert_eq!(Knob::Exposure.get(&Knob::Exposure.set(&s, 99.0)), Print::EXPOSURE_RANGE.1);
    // Twin: a value inside the range is written as given.
    assert_eq!(Knob::Exposure.get(&Knob::Exposure.set(&s, 0.75)), 0.75);
}

#[test]
fn lighting_s_points_reach_a_whole_window_either_way_on_colour_and_on_black_and_white() {
    let colour = PipelineSettings::rest(oni_settings::ConversionMode::Negative, true);
    let mono = PipelineSettings::rest(oni_settings::ConversionMode::Monochrome, true);
    for s in [&colour, &mono] {
        for knob in [Knob::WhitePoint, Knob::BlackPoint] {
            assert_eq!(knob.set(s, 1.0).print, knob.set(s, 9.0).print, "{knob:?} held at +100 %");
            assert_eq!(knob.get(&knob.set(s, -1.0)), -1.0, "{knob:?} reaches -100 %");
            // Twin: a third of the window is not the end of the track.
            assert_ne!(knob.get(&knob.set(s, 1.0)), knob.get(&knob.set(s, 1.0 / 3.0)), "{knob:?}");
        }
    }
    // A channel's own points keep their reach, laid on Lighting's.
    assert_eq!(Knob::ChannelWhite(Channel::Red).get(&Knob::ChannelWhite(Channel::Red).set(&colour, 1.0)), Print::CHANNEL_WHITE_RANGE.1);
    assert_eq!(Knob::ChannelBlack(Channel::Blue).get(&Knob::ChannelBlack(Channel::Blue).set(&colour, -1.0)), Print::CHANNEL_BLACK_RANGE.0);
}

#[test]
fn a_channels_point_writes_its_own_channel_on_the_global_tracks() {
    let s = PipelineSettings::rest(oni_settings::ConversionMode::Negative, true);
    let red = Knob::ChannelWhite(Channel::Red).set(&s, 0.2);
    assert_eq!(red.print.channel_white, [0.2, 0.0, 0.0]);
    assert_eq!(FieldSet::between(&s, &red).iter().collect::<Vec<_>>(), vec![Field::Print]);
    let blue = Knob::ChannelBlack(Channel::Blue).set(&s, -9.0);
    assert_eq!(blue.print.channel_black, [0.0, 0.0, Print::CHANNEL_BLACK_RANGE.0]);
    assert_eq!(Knob::ChannelWhite(Channel::Green).set(&s, 9.0).print.channel_white[1], Print::CHANNEL_WHITE_RANGE.1);
    // Twin: the global white point is not the channel's, and stays where it was.
    assert_eq!(red.print.white_point, s.print.white_point);
    assert_ne!(Knob::ChannelWhite(Channel::Green).get(&red), 0.2);
}

#[test]
fn a_channels_mid_and_contrast_write_their_own_channel_and_hold_their_tracks() {
    let s = PipelineSettings::rest(oni_settings::ConversionMode::Digital, true);
    let green = Knob::ChannelMid(Channel::Green).set(&s, 0.1);
    assert_eq!((green.print.channel_mid, green.print.channel_contrast), ([0.0, 0.1, 0.0], [0.0; 3]));
    assert_eq!(FieldSet::between(&s, &green).iter().collect::<Vec<_>>(), vec![Field::Print]);
    assert_eq!(Knob::ChannelMid(Channel::Red).set(&s, 9.0).print.channel_mid[0], Print::ZONE_RANGE.1);
    assert_eq!(Knob::ChannelContrast(Channel::Blue).set(&s, -9.0).print.channel_contrast[2], Print::CHANNEL_CONTRAST_RANGE.0);
    let soft = Knob::Bloom.set(&s, 99.0);
    assert_eq!(soft.bloom.size, oni_settings::blocks::Bloom::RANGE.1);
    assert_eq!(FieldSet::between(&s, &soft).iter().collect::<Vec<_>>(), vec![Field::Bloom]);
    // Twin: Lighting's own contrast is not the channel's, and stays where it was.
    let red = Knob::ChannelContrast(Channel::Red).set(&s, 0.3);
    assert_eq!((red.print.contrast, Knob::Contrast.get(&red)), (s.print.contrast, s.print.contrast));
    assert_ne!(Knob::ChannelContrast(Channel::Green).get(&red), 0.3);
}

#[test]
fn temperature_and_tint_move_on_axes_that_leave_each_other_alone() {
    let s = PipelineSettings::default();
    let warm = Knob::Temperature.set(&s, 0.8);
    assert!((Knob::Temperature.get(&warm) - 0.8).abs() < 1e-6);
    assert!(Knob::Tint.get(&warm).abs() < 1e-6);
    let both = Knob::Tint.set(&warm, -0.3);
    assert!((Knob::Temperature.get(&both) - 0.8).abs() < 1e-6 && (Knob::Tint.get(&both) + 0.3).abs() < 1e-6);
    // Twin: writing red alone moves both readings, which the axes exist to avoid.
    let mut raw = s.clone();
    raw.print.red.exposure = 0.8;
    assert!(Knob::Tint.get(&raw).abs() > 0.1);
}

#[test]
fn the_gains_temperature_and_tint_move_apart_and_hold_the_gains_mean() {
    let mut s = PipelineSettings::default();
    s.gains.stops = [0.3, -0.1, -0.5];
    let mean = |s: &PipelineSettings| s.gains.stops.iter().sum::<f32>() / 3.0;
    let warm = Knob::GainTemperature.set(&s, 0.6);
    assert!((Knob::GainTemperature.get(&warm) - 0.6).abs() < 1e-6);
    assert!((Knob::GainTint.get(&warm) - Knob::GainTint.get(&s)).abs() < 1e-6 && (mean(&warm) - mean(&s)).abs() < 1e-6);
    let green = Knob::GainTint.set(&warm, 0.4);
    assert!((Knob::GainTint.get(&green) - 0.4).abs() < 1e-6 && (Knob::GainTemperature.get(&green) - 0.6).abs() < 1e-6);
    assert!((mean(&green) - mean(&s)).abs() < 1e-6);
    assert_eq!(FieldSet::between(&s, &green).iter().collect::<Vec<_>>(), vec![Field::Gains]);
    // Twin: moving red alone shifts the tint and the mean, which the axes exist to avoid.
    let red = Knob::Gain(Channel::Red).set(&s, 0.9);
    assert!((Knob::GainTint.get(&red) - Knob::GainTint.get(&s)).abs() > 0.1 && (mean(&red) - mean(&s)).abs() > 0.1);
}

#[test]
fn the_film_exposure_moves_a_digital_photos_film_alone() {
    let s = PipelineSettings::rest(oni_settings::ConversionMode::Digital, true);
    let over = Knob::FilmExposure.set(&s, 9.0);
    assert_eq!((Knob::FilmExposure.get(&over), over.film().map(|f| f.stock)), (VirtualFilm::EXPOSURE_RANGE.1, s.film().map(|f| f.stock)));
    assert_eq!(FieldSet::between(&s, &over).iter().collect::<Vec<_>>(), vec![Field::VirtualFilm]);
    // Twin: a negative shot on no film keeps its settings whole.
    let negative = PipelineSettings::rest(oni_settings::ConversionMode::Negative, true);
    assert_eq!(Knob::FilmExposure.set(&negative, 1.0), negative);
}

/// C, M and Y are each band's filter alone, in stops either way: one moved leaves the others, the three moved together
/// move the light and leave Temperature and Tint, which read their differences.
#[test]
fn c_m_and_y_move_one_band_each_and_together_the_light() {
    let cmy = |s: &PipelineSettings| Channel::ALL.map(|c| Knob::Filtration(c).get(s));
    let s = Knob::Tint.set(&Knob::Temperature.set(&PipelineSettings::default(), 0.8), -0.3);
    let before = cmy(&s);
    let cyan = Knob::Filtration(Channel::Red).set(&s, before[0] - 0.4);
    let after = cmy(&cyan);
    assert!((after[0] - before[0] + 0.4).abs() < 1e-6 && after[1] == before[1] && after[2] == before[2], "{after:?}");
    // The three a stop down: the light a stop down, Temperature and Tint where they were.
    let darker = Channel::ALL.into_iter().fold(s.clone(), |t, c| Knob::Filtration(c).set(&t, Knob::Filtration(c).get(&t) - 1.0));
    let mean = |s: &PipelineSettings| s.print.filters().iter().sum::<f32>() / 3.0;
    assert!((mean(&darker) - mean(&s) + 1.0).abs() < 1e-6);
    assert!((Knob::Temperature.get(&darker) - 0.8).abs() < 1e-6 && (Knob::Tint.get(&darker) + 0.3).abs() < 1e-6);
    // Each read written back moves nothing, to the bit, and a value past the track is held at its end.
    for c in Channel::ALL {
        assert_eq!(Knob::Filtration(c).set(&s, before[c as usize]), s);
    }
    assert_eq!(Knob::Filtration(Channel::Blue).range(&s), Some(oni_settings::tone::Print::FILTER_RANGE));
    // Twin: Temperature moved instead shifts two bands at once.
    let warmer = cmy(&Knob::Temperature.set(&s, 1.2));
    assert!(warmer[0] != before[0] && warmer[2] != before[2]);
}

/// Temperature, Tint and the three filters reach ±4, Vignette ±8: a value inside the track holds, one past it is held at
/// its end.
#[test]
fn the_colour_filters_reach_four_stops_and_the_vignette_eight() {
    let s = PipelineSettings::default();
    for knob in [Knob::Temperature, Knob::Tint, Knob::Filtration(Channel::Red), Knob::Filtration(Channel::Blue), Knob::Vignette] {
        let end = if knob == Knob::Vignette { 8.0 } else { 4.0 };
        assert_eq!(knob.range(&s), Some((-end, end)), "{knob:?}");
        let near = |a: f32, b: f32| (a - b).abs() < 1e-5;
        assert!(near(knob.get(&knob.set(&s, end - 0.5)), end - 0.5) && near(knob.get(&knob.set(&s, 0.5 - end)), 0.5 - end), "{knob:?} holds half a stop under its end");
        assert!(near(knob.get(&knob.set(&s, end + 0.5)), end) && near(knob.get(&knob.set(&s, -end - 0.5)), -end), "{knob:?} held at its end");
    }
    // Twin: the former tracks, ±2 and ±1.5, would have held 3.5 at their end.
    assert!(3.5_f32.clamp(-2.0, 2.0) != 3.5 && 3.5_f32.clamp(-1.5, 1.5) != 3.5);
}

#[test]
fn a_stretch_narrows_a_channels_window_from_its_black_and_reads_back() {
    use oni_settings::frame::RollReference;
    use oni_settings::{ConversionMode, Id};
    let mut s = PipelineSettings::rest(ConversionMode::Negative, true);
    s.roll_reference = Some(RollReference { id: Id::new(), stops: [0.0; 3], black: [0.2; 3], white: [0.5; 3], generic: true, ..Default::default() });
    let (lo, hi) = (graduation::value(0.2, s.mode), graduation::value(0.5, s.mode));
    s.levels.green.black = lo;
    s.levels.green.white = hi;
    let at_rest = Knob::Stretch(Channel::Green).get(&s);
    assert!(at_rest.abs() < 1e-5, "the reference's own span reads no stretch: {at_rest}");
    let moved = Knob::Stretch(Channel::Green).set(&s, 0.5);
    assert_eq!(moved.levels.green.black, lo, "the anchored black stays");
    assert!(((moved.levels.green.white - lo) - (hi - lo) / 1.5).abs() < 1e-4, "a half more contrast: {}", moved.levels.green.white);
    assert!((Knob::Stretch(Channel::Green).get(&moved) - 0.5).abs() < 1e-4);
    assert_eq!(moved.levels.red, s.levels.red, "the other channels stay");
    assert_eq!(FieldSet::between(&s, &moved).iter().collect::<Vec<_>>(), vec![Field::Levels]);
    // Twin: a stretch of zero lays the reference's span back whatever the window was.
    let back = Knob::Stretch(Channel::Green).set(&moved, 0.0);
    assert!((back.levels.green.white - hi).abs() < 1e-4);
    // Twin: a photo on no roll has no span to stretch from.
    let alone = PipelineSettings::rest(ConversionMode::Negative, true);
    assert_eq!(Knob::Stretch(Channel::Green).set(&alone, 0.5), alone);
    assert_eq!(Knob::Stretch(Channel::Green).get(&alone), 0.0);
}
