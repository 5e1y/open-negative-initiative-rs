//! The export presets the hand saves: each a name and every setting it writes, kept in the preferences.

use oni_export::{Format, Preset, Resize, Settings};
use oni_i18n::tr;
use serde_json::Value;

/// The preference holding them, in the order saved.
pub const KEPT: &str = "exportPresets";

#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    pub name: String,
    pub settings: Settings,
}

/// What the name sheet names: the settings as they stand, or the saved preset at that place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Naming {
    Save,
    Rename(usize),
}

/// The preference's value: each preset's name and its settings as the settings' own preference writes them.
pub fn to_value(kept: &[Kept]) -> Value {
    let item = |k: &Kept| serde_json::json!({ "name": k.name, "settings": serde_json::from_str::<Value>(&k.settings.raw_value()).unwrap_or_default() });
    Value::Array(kept.iter().map(item).collect())
}

/// Read back tolerantly: an item without a name or settings is left out, never the rest.
pub fn from_value(value: Option<&Value>) -> Vec<Kept> {
    let items = value.and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    let read = |v: &Value| {
        let name = v.get("name")?.as_str()?.trim();
        let settings = Settings::from_raw_value(&v.get("settings")?.to_string())?;
        (!name.is_empty()).then(|| Kept { name: name.to_owned(), settings })
    };
    items.iter().filter_map(read).collect()
}

/// A built-in preset's name as the picker shows it.
pub fn title(preset: Preset) -> &'static str {
    match preset {
        Preset::Instagram => tr("Instagram"),
        Preset::FullDisplay => tr("Display"),
        Preset::FullPrint => tr("Print"),
        Preset::Web => tr("Web"),
    }
}

/// What a preset writes, as its line and the picker at rest say it: format, space and size.
pub fn summary(settings: &Settings) -> String {
    let format = match settings.format() {
        Format::Tiff16 => tr("TIFF 16-bit"),
        Format::Jpeg => tr("JPEG"),
    };
    let size = match settings.resize {
        Resize::Full => tr("Full resolution").to_owned(),
        Resize::LongestEdge(n) => tr!("{n} px", n = n),
        Resize::ShortestEdge(n) => tr!("{n} px on the short edge", n = n),
    };
    format!("{format} · {} · {size}", settings.space().title())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::Preferences;
    use oni_colour::Space;

    fn web() -> Settings {
        let mut web = Settings::default();
        web.set_space(Space::Srgb);
        web.resize = Resize::LongestEdge(2048);
        web
    }

    #[test]
    fn saved_presets_read_back_as_written() {
        let mut client = Settings::default();
        client.set_format(Format::Tiff16);
        client.set_space(Space::AdobeRgb);
        let kept = vec![Kept { name: "Client TIFF".into(), settings: client }, Kept { name: "Web 2048".into(), settings: web() }];
        let value = to_value(&kept);
        assert_eq!(from_value(Some(&value)), kept);
        assert_eq!(value[1]["settings"]["resizePixels"], 2048, "the settings in their own preference's words");
        // Twin: an item without a name, or a value that is no list, reads as nothing, the rest kept.
        let mut broken = value.clone();
        broken[0]["name"] = Value::from("  ");
        assert_eq!(from_value(Some(&broken)), kept[1..]);
        assert!(from_value(Some(&Value::from("Client TIFF"))).is_empty());
        assert!(from_value(None).is_empty());
    }

    #[test]
    fn a_summary_names_the_format_the_space_and_the_size() {
        assert_eq!(summary(&Preset::Web.applied(&Settings::default())), "JPEG · sRGB · 2048 px");
        assert_eq!(summary(&Preset::FullPrint.applied(&Settings::default())), "TIFF 16-bit · Adobe RGB · Full resolution");
        let mut short = web();
        short.resize = Resize::ShortestEdge(1440);
        assert_eq!(summary(&short), "JPEG · sRGB · 1440 px on the short edge");
        // Twin: the quality is not among what the summary says, so two qualities read alike.
        let mut lower = Preset::Web.applied(&Settings::default());
        lower.jpeg_quality = 0.5;
        assert_eq!(summary(&lower), summary(&Preset::Web.applied(&Settings::default())));
    }

    /// 1.5.6 (eac39604) reads `preferences.json` whole as an object, its export settings with the
    /// decoder this build keeps unchanged, and writes it back with every key it does not know.
    #[test]
    fn the_presets_file_still_reads_in_1_5_6() {
        let dir = std::env::temp_dir().join(format!("oni-app-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut prefs = Preferences::load(&dir);
        let saved = vec![Kept { name: "Web 2048".into(), settings: web() }];
        prefs.set(KEPT, to_value(&saved)).unwrap();
        prefs.set(oni_export::settings::PREFERENCE_KEY, Value::from(web().raw_value())).unwrap();
        let file: Value = serde_json::from_slice(&std::fs::read(Preferences::file_path(&dir)).unwrap()).unwrap();
        assert!(file.is_object(), "a file that is no object 1.5.6 sets aside whole");
        let read = file[oni_export::settings::PREFERENCE_KEY].as_str().and_then(Settings::from_raw_value);
        assert_eq!(read, Some(web()), "1.5.6 opens on the settings written");
        assert!(!file.to_string().contains("\"Web\""), "no built-in preset is written by its name, which 1.5.6 lacks");
        Preferences::load(&dir).set("soundMuted", Value::from(true)).unwrap();
        assert_eq!(from_value(Preferences::load(&dir).value(KEPT)), saved, "a key 1.5.6 writes keeps the presets");
        // Twin: the settings named by a preset in place of their own words read as nothing in 1.5.6.
        assert_eq!(Settings::from_raw_value("\"Web\""), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
