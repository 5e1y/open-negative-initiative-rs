//! A photo's scratches in its sidecar: written only where one is repaired and read back as stored, none in a photo of an
//! earlier format, and a photo without one read as before. Each verdict has a twin.

use oni_settings::cg::Point;
use oni_settings::document::VERSION;
use oni_settings::frame::Scratch;
use oni_settings::migrate::{self, chain};
use oni_settings::{ConversionMode, Document, PipelineSettings};
use serde_json::{Value, json};

fn stored(settings: &PipelineSettings) -> Value {
    migrate::reshape::as_stored(&Document::of(settings.clone()), VERSION)
}

fn read(document: &Value) -> PipelineSettings {
    migrate::document(&serde_json::to_vec(document).unwrap()).unwrap().document.settings
}

#[test]
fn a_scratch_is_written_with_its_path_and_base_and_a_photo_storing_none_reads_none_whatever_its_format() {
    let rest = PipelineSettings::rest(ConversionMode::Negative, true);
    let repaired = PipelineSettings { scratches: vec![Scratch::new(vec![Point::new(0.02, 0.221), Point::new(0.98, 0.229)], [0.41, 0.36, 0.29])], ..rest.clone() };
    let written = stored(&repaired);
    assert_eq!(read(&written).scratches, repaired.scratches, "its name, its path and the base it was measured on");
    assert!(VERSION >= chain::SCRATCHES_VERSION && written["version"] == json!(VERSION));
    let bare = stored(&rest);
    assert!(bare["settings"].get("scratches").is_none(), "none is written without a scratch");
    for version in [chain::SCRATCHES_VERSION - 1, VERSION] {
        let mut older = bare.clone();
        older["version"] = json!(version);
        assert_eq!(read(&older), rest, "{version}");
    }
    // Twin: the same photo storing one no longer reads as one storing none.
    assert!(written["settings"].get("scratches").is_some() && read(&written) != rest);
}

#[test]
fn a_clear_film_is_written_only_once_picked_and_a_photo_of_this_format_without_one_reads_none() {
    let rest = PipelineSettings::rest(ConversionMode::Monochrome, false);
    let bare = stored(&rest);
    assert!(bare["settings"].get("clearFilm").is_none() && bare["version"] == json!(VERSION));
    assert_eq!(read(&bare).clear_film, None);
    let picked = PipelineSettings { clear_film: Some([0.41, 0.36, 0.29]), ..rest.clone() };
    let written = stored(&picked);
    assert_eq!(read(&written), picked);
    // Twin: the same photo with one no longer reads as one without.
    assert!(written["settings"].get("clearFilm").is_some() && read(&written) != rest);
}
