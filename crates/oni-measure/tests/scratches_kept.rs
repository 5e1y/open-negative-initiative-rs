//! A roll measured again keeps each frame's repaired scratches with its dust, and its bare film is read with neither.

use oni_measure::{key, roll};
use oni_settings::cg::{Point, Rect};
use oni_settings::frame::{Correction, Scratch};
use oni_settings::{ConversionMode, PipelineSettings};

#[test]
fn a_roll_prepared_again_keeps_its_scratches_and_its_base_is_read_without_them() {
    let window = Rect::new(0.1, 0.1, 0.8, 0.8);
    for mode in [ConversionMode::Negative, ConversionMode::Positive] {
        let mut before = PipelineSettings::rest(mode, true);
        before.corrections = vec![Correction::new(vec![Point::new(0.4, 0.4)])];
        before.scratches = vec![Scratch::new(vec![Point::new(0.0, 0.2), Point::new(1.0, 0.21)], [0.4; 3])];
        before.clear_film = Some([0.4, 0.3, 0.2]);
        before.print.exposure = 0.7;
        let again = if mode == ConversionMode::Positive { roll::slide(&before, window, None, 0.0) } else { roll::start(&before, mode, window, None, 0.0) };
        assert_eq!((&again.scratches, &again.corrections), (&before.scratches, &before.corrections), "{mode:?}");
        // The clear film was picked on the preparation this one replaces.
        assert_eq!(again.clear_film, None, "{mode:?}");
        // Twin: the look, which a measure starts from rest, did go.
        assert_ne!(again.print.exposure, before.print.exposure, "{mode:?}");
        let bare = key::bare(&before);
        assert!(bare.scratches.is_empty() && bare.corrections.is_empty(), "{mode:?}");
    }
}
