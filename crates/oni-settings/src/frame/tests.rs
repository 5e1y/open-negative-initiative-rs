use super::*;

#[test]
fn a_films_raw_rests_on_its_own_channels_and_a_digital_photos_on_its_matrix() {
    use crate::{ConversionMode, PipelineSettings};
    assert!(PipelineSettings::rest(ConversionMode::Negative, true).camera_channels);
    let old = RollReference { id: Id::new(), stops: [0.0; 3], black: [0.1; 3], white: [0.9; 3], ..Default::default() };
    let read: RollReference = serde_json::from_value(serde_json::to_value(&old).unwrap()).unwrap();
    assert!(!read.camera_channels && serde_json::to_value(&old).unwrap().get("cameraChannels").is_none());
    // A slide's and a monochrome roll's RAW rest on their own channels too, a digital photo's on its matrix; a TIFF has none.
    for mode in [ConversionMode::Positive, ConversionMode::Monochrome, ConversionMode::Digital] {
        assert_eq!(PipelineSettings::rest(mode, true).camera_channels, !mode.is_digital(), "{mode:?}");
        assert!(!PipelineSettings::rest(mode, false).camera_channels, "twin: {mode:?} from no mosaic");
    }
    assert!(!PipelineSettings::rest(ConversionMode::Negative, false).camera_channels);
}

#[test]
fn a_correction_missing_its_radius_reads_the_default_brush() {
    let full = Correction { id: Id::new(), stroke: vec![Point::new(0.12, 0.34), Point::new(0.56, 0.78)], radius: 9.5, gesture: Some(Id::new()) };
    let mut value = serde_json::to_value(&full).unwrap();
    assert_eq!(serde_json::from_value::<Correction>(value.clone()).unwrap(), full);
    value.as_object_mut().unwrap().remove("radius");
    let read: Correction = serde_json::from_value(value).unwrap();
    assert_eq!(read.radius, Correction::DEFAULT_RADIUS);
    assert_eq!((read.id, &read.stroke), (full.id, &full.stroke));
    // Twin: a radius actually written is not the default.
    assert_ne!(full.radius, Correction::DEFAULT_RADIUS);
}

/// `RGBPasses.selfCheck`'s pass orders.
#[test]
fn the_pass_order_is_the_one_carrying_most_light_in_capture_order() {
    let lit = [[0.05, 0.69, 0.26], [0.94, 0.04, 0.02], [0.10, 0.20, 0.70]];
    assert_eq!(PassOrder::fitting(&lit), Some(PassOrder::Grb));
    // Two files both leaning red still read as one order, the one carrying the most light.
    let crossed = [[0.5, 0.4, 0.1], [0.6, 0.3, 0.1], [0.1, 0.2, 0.7]];
    assert_eq!(PassOrder::fitting(&crossed), Some(PassOrder::Grb));
    // Twin: the same files taken in another order read as that order.
    assert_eq!(PassOrder::fitting(&[lit[1], lit[0], lit[2]]), Some(PassOrder::Rgb));
    assert_eq!(PassOrder::fitting(&lit[..2]), None);
    assert_eq!(PassOrder::Bgr.label(), "B G R");
    assert_eq!(serde_json::to_string(&PassOrder::Grb).unwrap(), "\"grb\"");
}

#[test]
fn a_fit_missing_keys_reads_the_identity() {
    let read: Fit = serde_json::from_str(r#"{"dx":0.25}"#).unwrap();
    assert_eq!(read, Fit { dx: 0.25, ..Fit::default() });
    assert_ne!(read, Fit::default());
}

#[test]
fn the_crop_display_flag_never_enters_the_document() {
    let bypassed = Geometry { crop_bypassed: true, ..Geometry::default() };
    let text = serde_json::to_string(&bypassed).unwrap();
    assert!(!text.contains("cropBypassed") && !text.contains("crop_bypassed"));
    let back: Geometry = serde_json::from_str(&text).unwrap();
    assert!(!back.crop_bypassed);
    assert!(text.contains("\"crop\":[[0.0,0.0],[1.0,1.0]]"));
}
