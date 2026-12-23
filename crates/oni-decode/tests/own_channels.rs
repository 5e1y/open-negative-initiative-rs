//! The matrix read off a RAW's header is the one its decode goes through: its own channels carried by it are the pixels
//! the decode makes with the matrix on.

use oni_decode::{Neutral, colour_matrix, decode_with};

#[test]
fn the_matrix_read_off_the_header_carries_the_own_channels_onto_the_decode() {
    let dir = std::env::temp_dir().join(format!("oni-own-channels-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let raw = dir.join("mosaic.dng");
    oni_fixtures::dng::mosaic_dng(&raw);
    let decoded = |matrix: bool| decode_with(&raw, 1.0, 0, Neutral::Negative, matrix, &|| {}).expect("LibRaw").0.pixels;
    let (own, through) = (decoded(false), decoded(true));
    let m = colour_matrix(&raw, Neutral::Negative).expect("a three-colour sensor");
    assert!(m.iter().all(|r| (r.iter().sum::<f64>() - 1.0).abs() < 1e-6), "a neutral stays as it is: {m:?}");
    let off = |m: &[[f64; 3]; 3]| {
        let apart = |(a, b): (&[f32; 4], &[f32; 4])| (0..3).map(|r| ((0..3).map(|c| m[r][c] * f64::from(a[c])).sum::<f64>() - f64::from(b[r])).abs()).fold(0.0, f64::max);
        own.iter().zip(&through).map(apart).fold(0.0, f64::max)
    };
    assert!(off(&m) < 1e-4, "{}", off(&m));
    // Twin: a slide's white is carried by another matrix, and none at all leaves the colours where the sensor saw them.
    assert!(off(&colour_matrix(&raw, Neutral::Slide).unwrap()) > 1e-4);
    assert!(off(&[[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]) > 1e-3);
    let _ = std::fs::remove_dir_all(&dir);
}
