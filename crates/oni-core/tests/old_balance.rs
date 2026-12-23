//! A photo of 1.6 opens on the balance it was left on: the hand's Temperature and Tint as they were, none at rest where
//! none was laid, whatever Settings' automatic balance and whatever the reading.

use oni_core::balance::{Auto, Outcome, opened};
use oni_settings::migrate::{self, Facts, M3, Mosaic, Refusal};
use oni_settings::{ConversionMode, PipelineSettings};
use std::path::{Path, PathBuf};

/// The last format 1.6 wrote.
const SIXTEEN: i64 = 22;

#[derive(serde::Deserialize)]
struct Kept {
    mosaic: bool,
    matrix: Option<M3>,
    scan: Option<(f64, f64)>,
}

/// Every sidecar of 1.6 and before in the corpus, as this build reads it.
fn old_photos() -> Vec<(PathBuf, PipelineSettings)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../oni-settings/tests/corpus");
    let mut out = Vec::new();
    for era in std::fs::read_dir(&root).unwrap().filter_map(|e| Some(e.ok()?.path())).filter(|p| p.is_dir()) {
        for file in std::fs::read_dir(&era).unwrap().filter_map(|e| Some(e.ok()?.path())) {
            let name = file.file_name().unwrap().to_string_lossy().into_owned();
            let Some(stem) = name.strip_suffix(".json").filter(|s| !s.ends_with(".facts")) else { continue };
            let Ok(facts) = std::fs::read(era.join(format!("{stem}.facts.json"))) else { continue };
            let kept: Kept = serde_json::from_slice(&facts).unwrap();
            let (matrix, scan, exif) = (|| Ok(kept.matrix), |_: &PipelineSettings| kept.scan.ok_or(Refusal::ScanUnknown), || None);
            let facts = Facts { mosaic: Mosaic::Known(kept.mosaic), matrix: &matrix, decode: &|| Ok(None), scan: &scan, exif: &exif };
            match migrate::converted(&std::fs::read(&file).unwrap(), &facts) {
                Ok(c) if c.from <= SIXTEEN => out.push((file, c.document.settings)),
                _ => {}
            }
        }
    }
    out
}

#[test]
fn a_photo_of_1_6_keeps_its_temperature_and_tint_as_it_opens() {
    let photos = old_photos();
    let touched = photos.iter().filter(|(_, s)| s.print.filters() != [0.0; 3]).count();
    assert!(photos.len() >= 30 && touched >= 5 && touched < photos.len(), "{} photos, {touched} balanced by hand", photos.len());
    let read = Outcome { reference: None, filters: [0.31, -0.17, 0.12] };
    for (file, s) in &photos {
        for default in [Some(Auto::Warm), Some(Auto::Neutral), Some(Auto::Cold)] {
            for outcome in [None, Some(&read)] {
                let next = opened(s, outcome, default).unwrap_or_else(|| s.clone());
                assert_eq!(next.print.filters(), s.print.filters(), "{} on {default:?}, read {}", file.display(), outcome.is_some());
            }
        }
    }
    // Twin: a photo a Prepare of 2.0 left at rest takes Settings' choice as it opens.
    let fresh = PipelineSettings::rest(ConversionMode::Negative, true);
    let laid = opened(&fresh, Some(&read), Some(Auto::Warm)).expect("a photo never balanced takes Settings' choice");
    assert_ne!(laid.print.filters(), fresh.print.filters());
}
