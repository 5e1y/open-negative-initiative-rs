//! Originals kept apart: their sidecars lie in a folder of the app's own, never beside the photo.

use super::{Error, Loaded, parsed, read, stored_at, url_for};
use std::path::{Path, PathBuf};

/// The sidecar `dir` keeps of `original`, named by its whole path.
fn kept_in(dir: &Path, original: &Path) -> PathBuf {
    let hash = original.as_os_str().as_encoded_bytes().iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3));
    let name = original.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    dir.join(format!("{hash:016x}-{name}.json"))
}

/// Each original kept apart and the folder of the app's own holding its sidecar: photos opened one at a time from
/// places the app keeps nothing in.
static APART: std::sync::RwLock<std::collections::BTreeMap<PathBuf, PathBuf>> = std::sync::RwLock::new(std::collections::BTreeMap::new());

/// Where `original`'s sidecar lies if it is kept apart.
pub(super) fn sidecar(original: &Path) -> Option<PathBuf> {
    APART.read().unwrap_or_else(|e| e.into_inner()).get(original).map(|dir| kept_in(dir, original))
}

/// `originals` keep their sidecars in `dir` from now on.
pub fn keep_apart(dir: &Path, originals: impl IntoIterator<Item = PathBuf>) {
    let mut apart = APART.write().unwrap_or_else(|e| e.into_inner());
    apart.extend(originals.into_iter().map(|o| (o, dir.to_path_buf())));
}

/// `originals` keep their sidecars beside them again, as a roll's photos do, whatever folder kept them apart.
pub fn keep_beside<'a>(originals: impl IntoIterator<Item = &'a Path>) {
    let mut apart = APART.write().unwrap_or_else(|e| e.into_inner());
    originals.into_iter().for_each(|o| _ = apart.remove(o));
}

/// `read` of the sidecar `dir` keeps of `original`, wherever that original keeps its own now: the photo of a roll too
/// reads there what was made of it standing alone.
pub fn read_apart(dir: &Path, original: &Path, mosaic: bool) -> Result<Loaded, Error> {
    let at = kept_in(dir, original);
    if at == url_for(original) {
        return read(original, mosaic);
    }
    let _wait = crate::waits::wait("sidecar::read_apart");
    parsed(stored_at(&at)?, original, mosaic)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An original kept apart has its sidecar in the keeping folder, two of the same name apart; any other stays beside
    /// its photo.
    #[test]
    fn an_original_kept_apart_has_its_sidecar_in_the_keeping_folder() {
        let dir = Path::new("/kept/photos");
        let (a, b) = (PathBuf::from("/dcim/one/IMG_1.jpg"), PathBuf::from("/dcim/two/IMG_1.jpg"));
        keep_apart(dir, [a.clone(), b.clone()]);
        let (sa, sb) = (url_for(&a), url_for(&b));
        assert!(sa.starts_with(dir) && sb.starts_with(dir) && sa != sb, "{sa:?} {sb:?}");
        assert!(sa.file_name().unwrap().to_string_lossy().ends_with("-IMG_1.jpg.json"));
        // Twin: an original not kept apart keeps its sidecar beside it.
        assert_eq!(url_for(Path::new("/dcim/three/IMG_2.jpg")), PathBuf::from("/dcim/three/IMG_2.jpg.json"));
    }
}
