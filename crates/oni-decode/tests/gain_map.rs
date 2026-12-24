//! A DNG's gain map is laid on its decode, whole, halved and read back from the disk alike; a file without one never moves.

use oni_decode::{HALF, Neutral, cache, decode_with};
use oni_fixtures::dng::{MOSAIC_H, MOSAIC_W, Tag, told_dng};
use std::path::Path;

/// Four maps of 2 × 2 points, one for each site of the pattern, `corner` the gain of the first point, 1 at the three others.
fn told(corner: [f32; 4]) -> Vec<Tag> {
    let mut list = 4u32.to_be_bytes().to_vec();
    for (i, g) in corner.iter().enumerate() {
        let site = [i as u32 / 2, i as u32 % 2];
        list.extend([9, 0x0103_0000, 0, 92, site[0], site[1], MOSAIC_H as u32, MOSAIC_W as u32, 0, 1, 2, 2, 2, 2].iter().flat_map(|v: &u32| v.to_be_bytes()));
        list.extend([1.0f64, 1.0, 0.0, 0.0].iter().flat_map(|v| v.to_be_bytes()));
        list.extend(1u32.to_be_bytes());
        list.extend([*g, 1.0, 1.0, 1.0].iter().flat_map(|v| v.to_be_bytes()));
    }
    vec![(51009, 7, list.len() as u32, list)]
}

fn read(path: &Path, side: usize) -> (usize, Vec<[f32; 4]>) {
    // The camera's own channels, where a gain is a plain product.
    let (l, _) = decode_with(path, 1.0, side, Neutral::Negative, false, &|| {}).unwrap();
    (l.width, l.pixels)
}

#[test]
fn a_dngs_gain_map_lifts_its_corner_on_every_reading() {
    let dir = std::env::temp_dir().join(format!("oni-gain-map-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = |name: &str, corner: Option<[f32; 4]>| {
        let path = dir.join(name);
        told_dng(&path, corner.map_or_else(Vec::new, told));
        path
    };
    let (bare, ones, lifted) = (file("bare.dng", None), file("ones.dng", Some([1.0; 4])), file("lifted.dng", Some([4.0, 3.0, 2.0, 1.5])));
    for side in [0, HALF] {
        let ((w, plain), (_, same), (_, up)) = (read(&bare, side), read(&ones, side), read(&lifted, side));
        assert_eq!(plain, same, "a map of ones moves nothing");
        let gain = |at: usize| -> [f32; 3] { std::array::from_fn(|c| up[at][c] / plain[at][c]) };
        let near = |a: [f32; 3], b: [f32; 3]| (0..3).all(|c| (a[c] - b[c]).abs() < 0.08);
        assert!(near(gain(0), [4.0, 2.5, 1.5]), "{side}: {:?}", gain(0));
        // Twin: the far corner is where the map rests at one.
        assert!(near(gain(plain.len() - 1), [1.0; 3]) && near(gain(w - 1), [1.0; 3]), "{side}: {:?}", gain(plain.len() - 1));
    }
    // Kept on the disk, then read back.
    let made = [0, HALF].map(|side| read(&lifted, side));
    cache::keep_in(dir.join("kept"), 1 << 30);
    for (side, made) in [0, HALF].into_iter().zip(made) {
        assert!(read(&lifted, side) == made && read(&lifted, side) == made, "{side}: read back otherwise");
    }
    assert!(std::fs::read_dir(dir.join("kept")).unwrap().count() >= 2);
    let _ = std::fs::remove_dir_all(&dir);
}
