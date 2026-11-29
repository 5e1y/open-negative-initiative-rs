//! Secret Sauce in the sidecar: written only when moved and read back as stored, held to its track, none in a photo of
//! this format or an earlier one that stores none, and a document that carries it past any build that cannot read it.
//! Each verdict has a twin.

use oni_settings::document::VERSION;
use oni_settings::migrate::{self, chain};
use oni_settings::{ConversionMode, Document, PipelineSettings};
use serde_json::{Value, json};

fn stored(settings: &PipelineSettings) -> Value {
    migrate::reshape::as_stored(&Document::of(settings.clone()), VERSION)
}

fn read(document: &Value) -> PipelineSettings {
    migrate::document(&serde_json::to_vec(document).unwrap()).unwrap().document.settings
}

fn sauced() -> PipelineSettings {
    let mut s = PipelineSettings::rest(ConversionMode::Negative, true);
    s.print.shoulder = 25.0;
    s
}

#[test]
fn secret_sauce_is_written_when_moved_and_a_photo_storing_none_reads_none_whatever_its_format() {
    let written = stored(&sauced());
    assert_eq!((written["settings"]["print"]["shoulder"].clone(), read(&written).print.shoulder), (json!(25.0), 25.0));
    assert!(written["version"].as_i64().unwrap() >= chain::SHOULDER_VERSION && VERSION >= chain::SHOULDER_VERSION);
    // At rest none is written, and a photo of this format or the one before that stores none reads none.
    let rest = stored(&PipelineSettings::rest(ConversionMode::Negative, true));
    assert!(rest["settings"]["print"].get("shoulder").is_none());
    for version in [chain::SHOULDER_VERSION - 1, VERSION] {
        let mut older = rest.clone();
        older["version"] = json!(version);
        assert_eq!(read(&older).print.shoulder, 0.0, "{version}");
    }
    // Twin: the same photo storing an amount reads it, one past the track on its end.
    let mut past = written.clone();
    past["settings"]["print"]["shoulder"] = json!(80.0);
    assert_eq!(read(&past).print.shoulder, 50.0);
}
