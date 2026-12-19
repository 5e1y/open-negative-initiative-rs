//! What an export of the roll will weigh, and a JPEG copy of a TIFF it wrote: the desktop's estimate on the phone's
//! export settings, and its JPEG writer on the TIFF's own pixels, so neither renders a photo again.

use crate::export::export_settings;
use crate::roll::kept;
use crate::{Core, Done, failed};
use oni_i18n::tr;
use std::path::{Path, PathBuf};

/// An export's weight in bytes, as JPEG and as 16-bit TIFF.
#[derive(uniffi::Record, Clone, Copy, Debug, PartialEq)]
pub struct Weights {
    pub jpeg: u64,
    pub tiff: u64,
}

#[uniffi::export]
impl Core {
    /// The photos at `indices` weighed as each format would write them: the open photo's preview, else the first's,
    /// rendered once and encoded, its bytes a pixel laid over every frame's kept pixels, read from header and sidecar.
    pub fn weigh(&self, indices: Vec<u32>) -> Done<Weights> {
        let (sample, photos, engine, negatives) = {
            let st = self.lock();
            let open = st.path().ok();
            let photos: Vec<(String, oni_settings::PipelineSettings)> = indices
                .iter()
                .filter_map(|i| st.photos.get(*i as usize))
                .map(|p| (p.clone(), if open.as_ref() == Some(p) { st.settings().clone() } else { kept(p) }))
                .collect();
            // The open photo, whose decode the screen holds, else the first photo weighed.
            let sample = open.map(|p| (p, st.settings().clone())).or_else(|| photos.first().cloned()).ok_or_else(|| failed(tr("No photo to weigh.")))?;
            (sample, photos, st.engine.clone(), st.negatives.clone())
        };
        let (path, settings) = sample;
        let negative = negatives.of(&engine, &path, oni_engine::render::Reading::of(&settings)).map_err(failed)?;
        let sample = oni_engine::export::sample(&engine, &negative, &settings, 1.0).ok_or_else(|| failed(tr("Full-resolution rendering failed.")))?;
        let kept_pixels = |(p, s): &(String, oni_settings::PipelineSettings)| {
            oni_decode::full_size(Path::new(p)).map_or(0.0, |(w, h)| {
                let (w, h) = oni_engine::export::cropped_size((w as f64, h as f64), s);
                w * h
            })
        };
        let pixels: f64 = photos.iter().map(kept_pixels).sum();
        let weighed = |jpeg: bool| oni_export::estimate(&sample, pixels, &export_settings(jpeg));
        Ok(Weights { jpeg: weighed(true), tiff: weighed(false) })
    }

    /// The 16-bit TIFF at `tiff` written again as a JPEG in `folder`, at the export's quality, its profile and its
    /// metadata kept; the JPEG's path. The folder is made if it is missing.
    pub fn jpeg_copy(&self, tiff: String, folder: String) -> Done<String> {
        let bytes = std::fs::read(&tiff).map_err(|e| failed(e.to_string()))?;
        let jpeg = oni_export::copy::jpeg_of_tiff(&bytes, export_settings(true).jpeg_quality).map_err(|f| failed(f.to_string()))?;
        let folder = PathBuf::from(folder);
        std::fs::create_dir_all(&folder).map_err(|e| failed(e.to_string()))?;
        let to = folder.join(format!("{}.jpg", oni_export::stem(Path::new(&tiff))));
        oni_settings::atomic::write_atomically(&to, &jpeg).map_err(|e| failed(e.to_string()))?;
        Ok(to.to_string_lossy().into_owned())
    }
}

#[cfg(test)]
mod tests {
    /// A file's pixels as 8-bit RGB, its width and height.
    fn rgb(file: &str) -> (Vec<u8>, u32, u32) {
        let picture = image::open(file).expect("a picture").to_rgb8();
        let (w, h) = picture.dimensions();
        (picture.into_raw(), w, h)
    }

    #[test]
    fn a_roll_weighs_near_what_its_export_writes() {
        let Some((root, core)) = crate::roll::tests::prepared("weigh") else { return crate::skipped("SKIPPED the weight: no device or nothing read") };
        core.open_photo(0).expect("a prepared photo");
        let one = core.weigh(vec![0]).expect("a weight");
        assert!(one.tiff > one.jpeg && one.jpeg > 0, "{one:?}");
        let three = core.weigh(vec![0, 1, 2]).expect("a weight");
        assert!((three.jpeg as f64 / one.jpeg as f64 - 3.0).abs() < 0.01, "three frames of one size: {three:?} {one:?}");
        let out = root.join("weighed");
        for (jpeg, weighed) in [(true, one.jpeg), (false, one.tiff)] {
            let exported = core.export(vec![0], jpeg, Some(out.to_string_lossy().into_owned())).expect("an export");
            let file = exported.files.first().expect("a file");
            assert_eq!(exported.folder, out.to_string_lossy(), "written where asked");
            let real = std::fs::metadata(file).expect("the file").len() as f64;
            assert!((weighed as f64 / real - 1.0).abs() <= 0.25, "jpeg {jpeg}: {weighed} weighed, {real} written");
        }
        // Twin: a frame left out weighs less.
        assert!(core.weigh(vec![0, 1]).expect("a weight").jpeg < three.jpeg);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_jpeg_copy_of_a_tiff_is_the_jpeg_its_export_writes() {
        let Some((root, core)) = crate::roll::tests::prepared("copy") else { return crate::skipped("SKIPPED the copy: no device or nothing read") };
        let at = |n: &str| Some(root.join(n).to_string_lossy().into_owned());
        let tiff = core.export(vec![1], false, at("tiff")).expect("an export").files.remove(0);
        let written = core.export(vec![1], true, at("jpeg")).expect("an export").files.remove(0);
        let copy = core.jpeg_copy(tiff.clone(), at("copies").unwrap()).expect("a copy");
        assert!(copy.ends_with(".jpg") && copy.contains("copies"), "{copy}");
        let ((ours, w, h), (theirs, tw, th)) = (rgb(&copy), rgb(&written));
        assert_eq!((w, h), (tw, th));
        assert_eq!((w, h), image::image_dimensions(&tiff).expect("the tiff's size"));
        let bytes = std::fs::read(&copy).unwrap();
        assert!(bytes.windows(12).any(|w| w == b"ICC_PROFILE\0"), "its profile kept");
        let mean = ours.iter().zip(&theirs).map(|(a, b)| f64::from(a.abs_diff(*b))).sum::<f64>() / ours.len() as f64;
        assert!(mean < 1.0, "mean error {mean} codes");
        // Twin: a JPEG is no TIFF to copy.
        assert!(core.jpeg_copy(written, at("again").unwrap()).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }
}
