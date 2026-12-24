//! A DNG of a camera LibRaw's table does not list reads on the matrix it carries; one the table lists reads the table's.

use oni_decode::decode;
use oni_fixtures::dng::{Tag, Z_F_MATRIX, mosaic_dng, signed_rationals, told_dng};
use std::path::PathBuf;

const LAMP: [f64; 9] = [1.0292, -0.2996, -0.2688, -0.553, 1.6283, -0.1152, -0.0614, 0.192, 0.5914];
const D65: u16 = 21;
const STANDARD_A: u16 = 17;

fn matrix(tag: u16, v: &[f64]) -> Tag {
    (tag, 10, v.len() as u32, signed_rationals(v))
}

fn light(tag: u16, code: u16) -> Tag {
    (tag, 3, 1, code.to_le_bytes().to_vec())
}

fn phone() -> Vec<Tag> {
    vec![(271, 2, 6, b"Apple\0".to_vec()), (272, 2, 14, b"iPhone 17 Pro\0".to_vec()), (50708, 2, 20, b"Apple iPhone 17 Pro\0".to_vec())]
}

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let dir = std::env::temp_dir().join(format!("oni-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Folder(dir)
    }

    fn pixels(&self, name: &str, told: Vec<Tag>) -> Vec<[f32; 4]> {
        let path = self.0.join(name);
        told_dng(&path, told);
        decode(&path, 1.0).unwrap_or_else(|e| panic!("{name}: {e:?}")).pixels
    }

    fn listed(&self) -> Vec<[f32; 4]> {
        let path = self.0.join("listed.dng");
        mosaic_dng(&path);
        decode(&path, 1.0).unwrap().pixels
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn apart(a: &[[f32; 4]], b: &[[f32; 4]]) -> f32 {
    a.iter().zip(b).flat_map(|(a, b)| (0..3).map(move |c| (a[c] - b[c]).abs())).fold(0.0, f32::max)
}

#[track_caller]
fn alike(name: &str, a: &[[f32; 4]], b: &[[f32; 4]]) {
    assert!(a == b, "{name}: {} and {} pixels, {} apart", a.len(), b.len(), apart(a, b));
}

#[test]
fn a_camera_the_table_does_not_list_reads_its_files_daylight_matrix() {
    let dir = Folder::new("files-matrix");
    let listed = dir.listed();
    let of = |lights: [u16; 2], matrices: [&[f64]; 2]| [phone(), vec![matrix(50721, matrices[0]), matrix(50722, matrices[1]), light(50778, lights[0]), light(50779, lights[1])]].concat();
    // The daylight matrix is the table's kind, whichever of the two the file names it.
    alike("second", &dir.pixels("second.dng", of([STANDARD_A, D65], [&LAMP, &Z_F_MATRIX])), &listed);
    alike("first", &dir.pixels("first.dng", of([D65, STANDARD_A], [&Z_F_MATRIX, &LAMP])), &listed);
    alike("alone", &dir.pixels("alone.dng", phone()), &listed);
    // Twin: the lamp's matrix is another picture.
    assert!(apart(&dir.pixels("lamp.dng", of([D65, STANDARD_A], [&LAMP, &Z_F_MATRIX])), &listed) > 1e-2);
}

#[test]
fn a_files_calibration_and_analog_balance_lie_over_its_matrix() {
    let dir = Folder::new("files-calibration");
    let listed = dir.listed();
    // Red's gain is said by the calibration and the balance, blue's by the calibration alone, each a power of two.
    let gains = [0.25, 1.0, 0.5];
    let under: Vec<f64> = (0..9).map(|i| Z_F_MATRIX[i] / gains[i / 3]).collect();
    let calibration: Vec<f64> = (0..9).map(|i| if i % 4 == 0 { [0.5, 1.0, 0.5][i / 3] } else { 0.0 }).collect();
    let balance: Vec<u8> = [5000u32, 10000, 10000].iter().flat_map(|n| [n.to_le_bytes(), 10000u32.to_le_bytes()].concat()).collect();
    let told = |calibrated: bool| {
        let mut t = [phone(), vec![matrix(50721, &under)]].concat();
        if calibrated {
            t.extend([matrix(50723, &calibration), (50727, 5, 3, balance.clone())]);
        }
        t
    };
    alike("calibrated", &dir.pixels("calibrated.dng", told(true)), &listed);
    // Twin: left aside, they move the colours.
    assert!(apart(&dir.pixels("bare.dng", told(false)), &listed) > 1e-2);
}

#[test]
fn a_camera_the_table_lists_reads_nothing_of_its_files_matrix() {
    let dir = Folder::new("table-matrix");
    let listed = dir.listed();
    let calibration: Vec<f64> = (0..9).map(|i| if i % 4 == 0 { 0.5 + 0.1 * i as f64 } else { 0.0 }).collect();
    alike("other", &dir.pixels("other.dng", vec![matrix(50721, &LAMP), matrix(50723, &calibration)]), &listed);
}

#[test]
fn a_dng_packed_as_jpeg_xl_says_so() {
    let dir = Folder::new("files-jpeg-xl");
    let refused = |name: &str, told: Vec<Tag>| {
        let path = dir.0.join(name);
        told_dng(&path, told);
        decode(&path, 1.0).err().map(|e| e.is_jpeg_xl())
    };
    assert_eq!(refused("packed.dng", [phone(), vec![(259, 3, 1, 52546u16.to_le_bytes().to_vec())]].concat()), Some(true));
    // Twin: the same file unpacked reads.
    assert_eq!(refused("plain.dng", phone()), None);
}

/// A sensor with no colour filter, its white and its middle on each channel alike.
#[test]
fn a_monochrome_sensor_reads_as_greys_on_its_white_level() {
    let dir = Folder::new("files-grey");
    let grey = |exposure: f64| {
        let path = dir.0.join("grey.dng");
        let counts: Vec<u8> = (0..32 * 32).flat_map(|i| (if i < 32 * 16 { u16::MAX } else { 16384 }).to_le_bytes()).collect();
        let long = |v: usize| (v as u32).to_le_bytes().to_vec();
        let short = |v: u16| v.to_le_bytes().to_vec();
        let mut tags: Vec<Tag> = vec![
            (254, 4, 1, long(0)), (256, 4, 1, long(32)), (257, 4, 1, long(32)), (258, 3, 1, short(16)), (259, 3, 1, short(1)), (262, 3, 1, short(34892)),
            (271, 2, 16, b"Leica Camera AG\0".to_vec()), (272, 2, 20, b"LEICA M99 MONOCHROM\0".to_vec()), (273, 4, 1, Vec::new()), (274, 3, 1, short(1)), (277, 3, 1, short(1)),
            (278, 4, 1, long(32)), (279, 4, 1, long(counts.len())), (284, 3, 1, short(1)), (50706, 1, 4, vec![1, 4, 0, 0]), (50717, 4, 1, long(65535)),
        ];
        tags.push(matrix(50730, &[exposure]));
        tags.sort_by_key(|t| t.0);
        let mut out = b"II*\0".to_vec();
        out.extend(long(8));
        oni_fixtures::dng::directory(&mut out, &tags, &counts, false);
        std::fs::write(&path, out).unwrap();
        decode(&path, 1.0).expect("a monochrome sensor").pixels
    };
    let read = grey(1.0);
    assert_eq!(read.len(), 32 * 32);
    assert!(read.iter().all(|p| p[0] == p[1] && p[1] == p[2]));
    assert!((read[0][0] - 2.0).abs() < 1e-3 && (read[32 * 31][0] - 0.5).abs() < 1e-3, "{:?} {:?}", read[0], read[32 * 31]);
    // Twin: its own exposure moves it.
    assert!((grey(0.0)[0][0] - 1.0).abs() < 1e-3);
}
