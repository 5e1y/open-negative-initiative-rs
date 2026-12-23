//! A sidecar written while a camera matrix shaped the decode takes that matrix's move on its film's
//! base into its gains, at its first read; written back, it is never moved again.

use oni_settings::sidecar::{self, WriteOptions};
use oni_settings::migrate::{self, Facts};
use oni_settings::{ConversionMode, PipelineSettings};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const MATRIX: [[f64; 3]; 3] = [[1.1242, -0.1665, -0.0092], [0.0277, 0.9493, -0.0627], [0.0104, -0.0133, 0.8966]];

fn aged(original: &Path, version: i64) {
    let path = sidecar::url_for(original);
    let current = oni_settings::document::decode(&std::fs::read(&path).unwrap()).unwrap();
    let value = oni_settings::migrate::reshape::as_stored(&current, version);
    std::fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
}

#[test]
fn a_sidecar_from_under_a_camera_matrix_keeps_its_look_through_its_gains_once() {
    let dir = std::env::temp_dir().join(format!("oni-retired-matrices-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (matched, other): (PathBuf, PathBuf) = (dir.join("P1070001.RW2"), dir.join("DSC_0001.ARW"));
    let held = matched.clone();
    migrate::install(Some(Arc::new(move |p: &Path, mosaic: Option<bool>, then: &mut dyn FnMut(&Facts)| {
        let mosaic = migrate::Mosaic::Known(mosaic.unwrap_or(true));
        then(&Facts { mosaic, matrix: &|| Ok((p == held).then_some(MATRIX)), decode: &|| Ok(None), scan: &|_| Err(migrate::Refusal::ScanUnknown), exif: &|| None })
    })));
    let mut edited = PipelineSettings { print_paper: None, ..PipelineSettings::rest(ConversionMode::Negative, true) };
    edited.print.exposure = 0.4;
    edited.gains.stops = [0.1, 0.0, -0.2];
    for original in [&matched, &other] {
        std::fs::write(original, b"raw").unwrap();
        sidecar::write(&edited, original, WriteOptions::default()).unwrap();
        aged(original, migrate::chain::MATRICES_RETIRED_VERSION - 1);
    }
    let read = sidecar::read(&matched, true).unwrap().settings;
    let by = migrate::matrices::on_base(&edited, &MATRIX).unwrap();
    assert!(by.iter().all(|v| v.abs() > 0.01), "{by:?}");
    assert!((0..3).all(|c| (read.gains.stops[c] - edited.gains.stops[c] - by[c]).abs() < 1e-6), "{:?}", read.gains);
    // Twin: a camera without a matrix keeps its gains.
    let kept = migrate::sixteen::on_pro(migrate::departure::read_back(migrate::chain::MATRICES_RETIRED_VERSION - 1, edited.clone()));
    assert_eq!(sidecar::read(&other, true).unwrap().settings, kept);
    // The read wrote nothing; a write brings the file, its gains moved once: a later read moves them no further.
    assert!(matches!(migrate::standing(&std::fs::read(sidecar::url_for(&matched)).unwrap()), migrate::Standing::Older(_)));
    sidecar::write(&read, &matched, WriteOptions::default()).unwrap();
    assert_eq!(migrate::standing(&std::fs::read(sidecar::url_for(&matched)).unwrap()), migrate::Standing::Current);
    assert_eq!(sidecar::read(&matched, true).unwrap().settings, read);
    // Twin: the chain run again on a file already moved would move it twice.
    let twice = migrate::matrices::caught_up(migrate::chain::MATRICES_RETIRED_VERSION - 1, read.clone(), &|| Ok(Some(MATRIX))).unwrap();
    assert_ne!(twice.gains, read.gains);
    migrate::install(None);
    let _ = std::fs::remove_dir_all(&dir);
}
