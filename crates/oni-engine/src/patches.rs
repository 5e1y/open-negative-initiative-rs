//! `CorrectionCache`: each dust correction's patch, generated once at full resolution and kept in
//! the caches folder under its key, so a render needs no photo identity to find it.

pub use oni_pipeline::corrections::PatchKey;
use oni_pipeline::resident::Patch;
use std::path::{Path, PathBuf};

/// This instance's folder of patches, under the caches folder every running ONI shares: one of its
/// own, named after the support folder that one instance at a time holds, so a quit purges its own.
pub fn caches() -> PathBuf {
    instance(&crate::system::caches(), &crate::system::support())
}

/// The folder under `caches` of the instance holding `support`, named by the path's FNV-1a hash,
/// which names no folder of the person's.
pub fn instance(caches: &Path, support: &Path) -> PathBuf {
    let hash = support.as_os_str().as_encoded_bytes().iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    caches.join("Instances").join(format!("{hash:016x}"))
}

/// The healer's revision, in each patch's name: a patch an older healer made, kept past a quit that never purged it,
/// is made again rather than laid.
const HEALER: u32 = 2;

/// A patch's file: its correction's id, the reading it was cut on and the healer that made it, so another decode finds none.
pub fn file(caches: &Path, key: PatchKey) -> PathBuf {
    caches.join("Corrections").join(format!("{}-{:016x}-h{HEALER}.tiff", key.id, key.reading))
}

/// The file of a patch cut on a reduced decode, beside the one a whole decode gives: laid until that one is made.
pub fn reduced_file(caches: &Path, key: PatchKey) -> PathBuf {
    file(caches, key).with_extension("reduced.tiff")
}

/// Written where the render looks for it, in single float.
pub fn write(caches: &Path, key: PatchKey, width: u32, height: u32, pixels: &[[f32; 4]]) -> Result<(), String> {
    written(&file(caches, key), (width, height), pixels, None)
}

/// A patch cut on the scan reduced to `patch.at`, with the place it was copied from when its search found one, so that the
/// whole decode's is copied from there too and a file shows what the screen showed.
pub fn write_reduced(caches: &Path, key: PatchKey, patch: &Patch, from: Option<(f64, f64)>) -> Result<(), String> {
    let mut said = patch.at.to_string();
    if let Some((x, y)) = from {
        said += &format!(" {x} {y}");
    }
    written(&reduced_file(caches, key), (patch.width, patch.height), &patch.pixels, Some(&said))
}

fn written(path: &Path, (width, height): (u32, u32), pixels: &[[f32; 4]], said: Option<&str>) -> Result<(), String> {
    std::fs::create_dir_all(path.parent().expect("a folder")).map_err(|e| e.to_string())?;
    let data: &[f32] = bytemuck::cast_slice(pixels);
    oni_settings::atomic::cached_with(path, |file| {
        let mut out = std::io::BufWriter::new(file);
        tiff::encoder::TiffEncoder::new(&mut out)
            .and_then(|mut e| {
                let mut image = e.new_image::<tiff::encoder::colortype::RGBA32Float>(width, height)?;
                if let Some(said) = said {
                    image.encoder().write_tag(tiff::tags::Tag::ImageDescription, said)?;
                }
                image.write_data(data)
            })
            .map_err(std::io::Error::other)?;
        std::io::Write::flush(&mut out)
    })
    .map_err(|e| e.to_string())
}

/// What a reduced patch's file says of it: the scale it was cut at, then the place it was copied from, if one was found.
fn said(caches: &Path, key: PatchKey) -> Option<Vec<f64>> {
    let file = std::io::BufReader::new(std::fs::File::open(reduced_file(caches, key)).ok()?);
    let words = tiff::decoder::Decoder::new(file).ok()?.get_tag_ascii_string(tiff::tags::Tag::ImageDescription).ok()?;
    words.split(' ').map(|w| w.parse().ok()).collect()
}

/// The place a patch cut on a reduced decode was copied from; none without one, or when its search fell back.
pub fn copied_from(caches: &Path, key: PatchKey) -> Option<(f64, f64)> {
    match said(caches, key)?[..] {
        [_, x, y] => Some((x, y)),
        _ => None,
    }
}

/// The finest patch made under `key`: the whole decode's, else a reduced one's.
pub fn finest(caches: &Path, key: PatchKey) -> Option<Patch> {
    if let Some((width, height, pixels)) = read(caches, key) {
        return Some(Patch { width, height, pixels, at: 1.0 });
    }
    let at = said(caches, key)?.first().copied().filter(|at| (0.0..1.0).contains(at))?;
    let (width, height, pixels) = crate::flat_fields::read_tiff(&reduced_file(caches, key))?;
    Some(Patch { width, height, pixels, at })
}

/// The patch's pixels and size; `None` while it has not been generated.
pub fn read(caches: &Path, key: PatchKey) -> Option<(u32, u32, Vec<[f32; 4]>)> {
    crate::flat_fields::read_tiff(&file(caches, key))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use oni_settings::id::Id;

    /// Whether the patch of `c` under the frame's settings `s` is on disk.
    pub(crate) fn made(caches: &Path, s: &oni_settings::PipelineSettings, c: &oni_settings::frame::Correction) -> bool {
        file(caches, PatchKey::of(s, c)).exists()
    }

    fn key(id: &str, reading: u64) -> PatchKey {
        PatchKey { id: Id::parse(id).unwrap(), reading }
    }

    #[test]
    fn a_patch_is_found_under_its_correction_and_the_reading_it_was_cut_on() {
        let at = key("0F2B6E4C-9A1D-4E7B-8C3A-5D6E7F809A1B", 0x2a);
        let caches = std::env::temp_dir().join(format!("oni-patches-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&caches);
        assert!(read(&caches, at).is_none(), "not generated yet");
        std::fs::create_dir_all(caches.join("Corrections")).unwrap();
        let path = file(&caches, at);
        assert!(path.ends_with("Corrections/0F2B6E4C-9A1D-4E7B-8C3A-5D6E7F809A1B-000000000000002a-h2.tiff"), "{}", path.display());
        let out = std::fs::File::create(&path).unwrap();
        let pixels: Vec<f32> = (0..6).flat_map(|i| [i as f32 / 6.0, 0.5, 0.25, 1.0]).collect();
        tiff::encoder::TiffEncoder::new(out).unwrap().write_image::<tiff::encoder::colortype::RGBA32Float>(3, 2, &pixels).unwrap();
        let (w, h, got) = read(&caches, at).unwrap();
        assert_eq!((w, h), (3, 2));
        assert!((got[4][0] - 4.0 / 6.0).abs() < 1e-6, "row 1 column 1 in place");
        // Twins: another correction's id, or the same one under another reading, finds nothing.
        assert!(read(&caches, key("11111111-2222-3333-4444-555555555555", 0x2a)).is_none());
        assert!(read(&caches, PatchKey { reading: 0x2b, ..at }).is_none());
        // A patch an older healer made under the same key is not laid: the healer's revision names the file.
        std::fs::rename(&path, caches.join("Corrections/0F2B6E4C-9A1D-4E7B-8C3A-5D6E7F809A1B-000000000000002a.tiff")).unwrap();
        assert!(read(&caches, at).is_none(), "an older healer's patch was read");
        let _ = std::fs::remove_dir_all(&caches);
    }

}
