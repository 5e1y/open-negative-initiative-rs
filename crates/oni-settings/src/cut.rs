//! One picture of a scan holding several: a small file naming the scan and the part of it the picture takes. It stands for
//! a photo wherever a photo's path goes, with its own sidecar beside it, and the scan is neither copied nor rewritten.

use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::path::{Path, PathBuf};

/// The extension of a picture cut from a scan.
pub const EXTENSION: &str = "oniframe";

const VERSION: u32 = 1;

/// A part of a scan as it stands upright, its sides as shares of the scan's, the origin at the top left.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Frame {
    /// The pixels the frame takes of a picture `width` by `height`, at least one each way: left, top, width, height.
    pub fn pixels(&self, (width, height): (usize, usize)) -> (usize, usize, usize, usize) {
        let span = |from: f64, to: f64, of: usize| {
            let last = of.saturating_sub(1);
            let a = ((from.clamp(0.0, 1.0) * of as f64).round() as usize).min(last);
            let b = ((to.clamp(0.0, 1.0) * of as f64).round() as usize).clamp(a + 1, of.max(a + 1));
            (a, b - a)
        };
        let ((x, w), (y, h)) = (span(self.left, self.right, width), span(self.top, self.bottom, height));
        (x, y, w, h)
    }

    /// How much of the smaller of the two they share.
    fn shares(&self, other: &Frame) -> f64 {
        let over = |a: f64, b: f64, c: f64, d: f64| (b.min(d) - a.max(c)).max(0.0);
        let area = |f: &Frame| (f.right - f.left) * (f.bottom - f.top);
        over(self.left, self.right, other.left, other.right) * over(self.top, self.bottom, other.top, other.bottom) / area(self).min(area(other))
    }

    fn stands(&self) -> bool {
        let inside = |a: f64, b: f64| a >= 0.0 && b <= 1.0 && a < b;
        inside(self.left, self.right) && inside(self.top, self.bottom)
    }
}

/// A picture cut from a scan: where the scan lies and the part it takes.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    pub scan: PathBuf,
    pub frame: Frame,
}

#[derive(Serialize, Deserialize)]
struct Stored {
    oniframe: u32,
    /// The scan's name where it lies beside the file, so a folder moves whole; its whole path elsewhere.
    scan: String,
    frame: Frame,
}

/// Whether `path` names a picture cut from a scan, told by its name alone.
pub fn is_cut(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION))
}

/// What the file at `path` cuts; none for a photo, or a file that says nothing it understands.
pub fn of(path: &Path) -> Option<Cut> {
    if !is_cut(path) {
        return None;
    }
    let stored: Stored = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    let sound = stored.oniframe <= VERSION && stored.frame.stands() && !is_cut(Path::new(&stored.scan));
    sound.then(|| Cut { scan: path.parent().unwrap_or(Path::new("")).join(&stored.scan), frame: stored.frame })
}

/// The file holding `path`'s pixels: its scan for a picture cut from one, itself for any other.
pub fn source(path: &Path) -> Cow<'_, Path> {
    of(path).map_or(Cow::Borrowed(path), |c| Cow::Owned(c.scan))
}

/// `items` in the order a scan is read, a row from left to right and the next under it; rows part where a frame's middle
/// lies under the first one's foot.
pub fn in_order<T>(items: &mut [T], frame: impl Fn(&T) -> Frame) {
    let middle = |f: Frame| (f.top + f.bottom) / 2.0;
    items.sort_by(|a, b| middle(frame(a)).total_cmp(&middle(frame(b))));
    let mut from = 0;
    while from < items.len() {
        let foot = frame(&items[from]).bottom;
        let to = from + items[from..].iter().take_while(|i| middle(frame(i)) < foot).count().max(1);
        items[from..to].sort_by(|a, b| frame(a).left.total_cmp(&frame(b).left));
        from = to;
    }
}

/// Lays `frames` as the pictures of `scan` in `folder`, in order, and takes away those it had there and that none of them
/// lies over. A frame laid over most of one keeps its file, so its settings; none leaves the scan whole.
pub fn lay(scan: &Path, folder: &Path, frames: &[Frame]) -> std::io::Result<Vec<PathBuf>> {
    let before: Vec<(PathBuf, Frame)> = laid(scan, folder).into_iter().filter_map(|p| of(&p).map(|c| (p, c.frame))).collect();
    let mut frames = frames.to_vec();
    in_order(&mut frames, |f| *f);
    // The pair that shares the most first, so a frame drawn wider never takes its neighbour's file.
    let mut pairs: Vec<(f64, usize, usize)> =
        frames.iter().enumerate().flat_map(|(i, f)| before.iter().enumerate().map(move |(k, b)| (f.shares(&b.1), i, k))).filter(|p| p.0 > 0.5).collect();
    pairs.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut files: Vec<Option<PathBuf>> = vec![None; frames.len()];
    for (_, i, k) in pairs {
        if files[i].is_none() && !files.contains(&Some(before[k].0.clone())) {
            files[i] = Some(before[k].0.clone());
        }
    }
    let stem = scan.file_stem().unwrap_or_default().to_string_lossy();
    let named = |n: usize, whole: bool| {
        let name = if whole { scan.file_name().unwrap_or_default().to_string_lossy() } else { stem.clone() };
        folder.join(format!("{name}-{n}.{EXTENSION}"))
    };
    // A namesake of another kind (a RAW beside its TIFF) already has its own pictures under that name.
    let whole = (1..=frames.len()).any(|n| named(n, false).exists() && before.iter().all(|b| b.0 != named(n, false)));
    let said = if scan.parent() == Some(folder) { scan.file_name().map(PathBuf::from).unwrap_or_default() } else { scan.to_path_buf() };
    let mut n = 0;
    let mut out: Vec<PathBuf> = Vec::with_capacity(frames.len());
    for (i, frame) in frames.iter().enumerate() {
        let at = files[i].clone().unwrap_or_else(|| {
            loop {
                n += 1;
                if !files.contains(&Some(named(n, whole))) {
                    return named(n, whole);
                }
            }
        });
        if of(&at).is_none_or(|c| c.frame != *frame || c.scan != scan) {
            let stored = Stored { oniframe: VERSION, scan: said.to_string_lossy().into_owned(), frame: *frame };
            crate::atomic::write_atomically(&at, &serde_json::to_vec_pretty(&stored)?)?;
        }
        out.push(at);
    }
    for (gone, _) in before.iter().filter(|b| !out.contains(&b.0)) {
        std::fs::remove_file(gone)?;
    }
    Ok(out)
}

/// The pictures of `scan` laid in `folder`, in their order along the scan.
pub fn laid(scan: &Path, folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    let mut out: Vec<(PathBuf, Frame)> =
        entries.flatten().map(|e| e.path()).filter_map(|p| of(&p).filter(|c| c.scan == scan).map(|c| (p, c.frame))).collect();
    in_order(&mut out, |c| c.1);
    out.into_iter().map(|c| c.0).collect()
}

/// A folder's photos with each scan whose pictures lie among them left to them, those in the scan's own place and order.
pub fn standing(photos: &mut Vec<String>) {
    let mut held: std::collections::HashMap<String, Vec<(String, Frame)>> = std::collections::HashMap::new();
    let present: std::collections::HashSet<String> = photos.iter().cloned().collect();
    photos.retain(|p| {
        if !is_cut(Path::new(p)) {
            return true;
        }
        // A picture whose scan is gone has nothing to show.
        if let Some(c) = of(Path::new(p))
            && let scan = c.scan.to_string_lossy().into_owned()
            && present.contains(&scan)
        {
            held.entry(scan).or_default().push((p.clone(), c.frame));
        }
        false
    });
    let scans = std::mem::take(photos);
    for scan in scans {
        match held.remove(&scan) {
            Some(mut cuts) => {
                in_order(&mut cuts, |c| c.1);
                photos.extend(cuts.into_iter().map(|c| c.0));
            }
            None => photos.push(scan),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HALVES: [Frame; 2] = [Frame { left: 0.0, top: 0.0, right: 0.5, bottom: 1.0 }, Frame { left: 0.5, top: 0.0, right: 1.0, bottom: 1.0 }];

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("oni-cut-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_scan_stands_as_its_pictures_and_is_left_as_it_was() {
        let dir = folder("stands");
        let scan = dir.join("strip.tif");
        std::fs::write(&scan, b"the scan").unwrap();
        let cuts = lay(&scan, &dir, &HALVES).unwrap();
        assert_eq!(cuts, [dir.join("strip-1.oniframe"), dir.join("strip-2.oniframe")]);
        assert_eq!(of(&cuts[1]), Some(Cut { scan: scan.clone(), frame: HALVES[1] }));
        assert_eq!(source(&cuts[0]), scan, "its pixels are the scan's");
        assert_eq!(source(&scan), scan, "twin: a scan is its own");
        let text = |p: &Path| p.to_string_lossy().into_owned();
        let mut photos = vec![text(&dir.join("a.tif")), text(&cuts[1]), text(&cuts[0]), text(&scan)];
        standing(&mut photos);
        assert_eq!(photos, [text(&dir.join("a.tif")), text(&cuts[0]), text(&cuts[1])], "in the scan's place, in its order");
        assert_eq!(std::fs::read(&scan).unwrap(), b"the scan");
        // The folder moved, its pictures follow their scan.
        let moved = dir.with_extension("moved");
        let _ = std::fs::remove_dir_all(&moved);
        std::fs::rename(&dir, &moved).unwrap();
        assert_eq!(source(&moved.join("strip-1.oniframe")), moved.join("strip.tif"));
        std::fs::remove_dir_all(&moved).unwrap();
    }

    #[test]
    fn a_scan_cut_again_keeps_the_frames_that_did_not_move() {
        let dir = folder("again");
        let scan = dir.join("strip.tif");
        std::fs::write(&scan, b"").unwrap();
        let cuts = lay(&scan, &dir, &HALVES).unwrap();
        let written = |p: &Path| std::fs::metadata(p).unwrap().modified().unwrap();
        let first = written(&cuts[0]);
        std::thread::sleep(std::time::Duration::from_millis(20));
        let moved = Frame { left: 0.52, ..HALVES[1] };
        let again = lay(&scan, &dir, &[HALVES[0], moved]).unwrap();
        assert_eq!(written(&again[0]), first, "its file, so its print and its settings");
        assert_eq!(of(&again[1]).unwrap().frame, moved, "twin: the one moved is written again");
        // The first taken out and another added after the second, which keeps its own file.
        let third = Frame { left: 0.1, right: 0.4, top: 0.0, bottom: 1.0 };
        assert_eq!(lay(&scan, &dir, &[moved]).unwrap(), [cuts[1].clone()]);
        let three = lay(&scan, &dir, &[moved, third]).unwrap();
        assert_eq!(three, [cuts[0].clone(), cuts[1].clone()], "in the scan's order");
        assert_eq!((laid(&scan, &dir), of(&three[1]).unwrap().frame), (three, moved));
        assert!(lay(&scan, &dir, &[]).unwrap().is_empty());
        assert!(laid(&scan, &dir).is_empty() && scan.exists(), "whole again, the scan still there");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_namesake_keeps_its_own_pictures_and_a_file_that_says_nothing_cuts_nothing() {
        let dir = folder("namesake");
        let (raw, tiff) = (dir.join("a.dng"), dir.join("a.tif"));
        let first = lay(&raw, &dir, &HALVES).unwrap();
        let second = lay(&tiff, &dir, &HALVES).unwrap();
        assert_eq!(laid(&raw, &dir), first, "the first scan's stay its own");
        assert_eq!(second[0], dir.join("a.tif-1.oniframe"));
        let broken = dir.join("b-1.oniframe");
        let inverted = r#"{"oniframe":1,"scan":"b.tif","frame":{"left":0.6,"top":0,"right":0.2,"bottom":1}}"#;
        let newer = r#"{"oniframe":9,"scan":"b.tif","frame":{"left":0,"top":0,"right":0.2,"bottom":1}}"#;
        for text in ["", "{}", inverted, newer] {
            std::fs::write(&broken, text).unwrap();
            assert_eq!(of(&broken), None, "{text}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_sheet_reads_row_after_row() {
        let at = |left: f64, top: f64| Frame { left, top, right: left + 0.2, bottom: top + 0.2 };
        // A strip lying a little askew keeps its order.
        let sheet = [at(0.0, 0.10), at(0.3, 0.08), at(0.6, 0.06), at(0.0, 0.5), at(0.3, 0.52)];
        let mut mixed = vec![sheet[4], sheet[1], sheet[3], sheet[2], sheet[0]];
        in_order(&mut mixed, |f| *f);
        assert_eq!(mixed, sheet);
        mixed.sort_by(|a, b| a.top.total_cmp(&b.top));
        assert_ne!(mixed, sheet, "twin: by height alone the leaning strip reads backwards");
    }

    #[test]
    fn a_frame_s_pixels_tile_the_scan_and_never_leave_it() {
        let [a, b] = HALVES.map(|f| f.pixels((101, 7)));
        assert_eq!((a.0 + a.2, b.0 + b.2), (b.0, 101), "side by side, none twice and none lost");
        let sliver = Frame { left: 0.9999, top: 0.0, right: 1.0, bottom: 1.0 };
        assert_eq!(sliver.pixels((10, 10)), (9, 0, 1, 10), "one pixel at least");
    }
}
