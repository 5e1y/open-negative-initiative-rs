//! A frame decoded whole and held as its file gives it: its floats, four times heavier, are made a band at a time as the
//! GPU takes them, so an export of a 47 MP photo never holds their 750 MB.

use super::decode::{composed, linear_scan, mosaic, place};
use super::*;
use oni_decode::Frame;
use oni_i18n::tr;

/// `Decoded` at full resolution, its pixels made when their rows are read.
pub struct Held {
    pub frame: Frame,
    pub full_width: f64,
    pub undeclared: Option<bool>,
    pub seed: [u32; 2],
}

impl Held {
    /// Every row turned into floats.
    pub fn whole(self) -> Decoded {
        let Held { frame, full_width, undeclared, seed } = self;
        let oni_decode::Linear { width, height, pixels } = frame.whole();
        Decoded { linear: Linear { width, height, pixels }, full_width, undeclared, seed }
    }
}

impl From<Decoded> for Held {
    fn from(d: Decoded) -> Held {
        let Decoded { linear: Linear { width, height, pixels }, full_width, undeclared, seed } = d;
        Held { frame: oni_decode::Linear { width, height, pixels }.into(), full_width, undeclared, seed }
    }
}

/// `decode_full_heard`, its pixels held as the file gives them; a frame of three passes is composed in floats.
pub fn held_full(path: &Path, reading: Reading, demosaicing: &dyn Fn()) -> Result<Held, String> {
    let one = |p: &Path, r: Reading| match oni_decode::route(p) {
        oni_decode::Branch::LinearRgb => linear_scan(p, None, r, 0),
        oni_decode::Branch::Plain => plain(p, r),
        oni_decode::Branch::Mosaic => mosaic(p, 0, &r, demosaicing),
    };
    match reading.passes.clone() {
        Some(passes) => composed(path, &passes, |p| one(p, reading.clone()).map(Held::whole)).map(Held::from),
        None => one(path, reading),
    }
}

/// A plain file whole, each band's curve undone as it is read.
fn plain(path: &Path, reading: Reading) -> Result<Held, String> {
    let _slot = place()?;
    let e = oni_decode::plain::held(path).ok_or(tr("no image reader takes it"))?;
    if e.gain_map {
        decode::gain_map_left(path);
    }
    let undeclared = e.icc.is_none().then_some(e.grey);
    let source = oni_colour::source::Source::of(e.icc.as_deref(), reading.source_encoding, e.grey);
    let full_width = e.frame.width as f64;
    let frame = e.frame.then(move |rows| source.linearise(rows, !reading.primaries_converted));
    Ok(Held { frame, full_width, undeclared, seed: decode::seed(path) })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A photo's bands, read in any size, are the pixels its whole read gives, its curve undone alike.
    #[test]
    fn a_photo_held_reads_by_bands_as_it_reads_whole() {
        let dir = std::env::temp_dir().join(format!("oni-held-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("photo.tif");
        image::RgbImage::from_fn(61, 47, |x, y| image::Rgb([(x * 4) as u8, (y * 5) as u8, (x * 3 + y) as u8])).save(&path).unwrap();
        let whole = decode::plain(&path, None, Reading::default()).unwrap();
        let held = held_full(&path, Reading::default(), &|| {}).unwrap();
        assert_eq!((held.full_width, held.undeclared, held.seed), (whole.full_width, whole.undeclared, whole.seed));
        let banded = |rows: usize, late: usize| {
            let mut out = vec![[0.0f32; 4]; 61 * 47];
            for (k, run) in out.chunks_mut(rows * 61).enumerate() {
                held.frame.read((k * rows + late).min(47 - run.len() / 61), run);
            }
            out
        };
        assert!([1, 8, 47].iter().all(|&rows| banded(rows, 0) == whole.linear.pixels));
        // Twin: bands read a row late are another picture.
        assert!(banded(8, 1) != whole.linear.pixels);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
