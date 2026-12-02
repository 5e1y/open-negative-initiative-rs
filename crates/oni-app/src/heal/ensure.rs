//! `ensureGenerated`: each stroke without a patch given one on its frame's full resolution, by the
//! editor's run and by every render written to a file alike, since a render lays only patches on disk.

use crate::render::Shared;
use oni_graph::Source;
use oni_pipeline::corrections::PatchKey;
use oni_settings::PipelineSettings;
use oni_settings::frame::Correction;
use std::collections::HashSet;
use std::path::Path;

/// A patch written: its key, whether its search fell back, and the offset it was copied from.
pub type Made = (PatchKey, bool, (f64, f64));

/// A patch written, or the key of one that could not be and why.
pub type Tried = Result<Made, (PatchKey, String)>;

/// The corrections of `s` holding a stroke whose patch is neither in `caches` nor in `skip`.
pub fn pending(caches: &Path, s: &PipelineSettings, skip: &HashSet<PatchKey>) -> Vec<usize> {
    let key = PatchKey::under(s);
    (0..s.corrections.len()).filter(|&i| !s.corrections[i].stroke.is_empty() && !skip.contains(&key(&s.corrections[i])) && !crate::patches::file(caches, key(&s.corrections[i])).exists()).collect()
}

/// The place in `s` of its first scratch with a part whose patch is neither in `caches` nor in `skip`.
fn scratch(caches: &Path, s: &PipelineSettings, skip: &HashSet<PatchKey>) -> Option<usize> {
    let key = PatchKey::under(s);
    let lacks = |part: Correction| !skip.contains(&key(&part)) && !crate::patches::file(caches, key(&part)).exists();
    s.scratches.iter().position(|one| one.parts().any(lacks))
}

/// Whether a repair of `s`, a scratch's or a speck's, lacks a patch on disk.
pub fn awaits(caches: &Path, s: &PipelineSettings) -> bool {
    scratch(caches, s, &HashSet::new()).is_some() || !pending(caches, s, &HashSet::new()).is_empty()
}

/// Each scratch, then each pending correction of the settings `latest` gives, read again before each patch, made on `full`
/// in the order `next` picks, until none is left or `latest` gives none; one failed joins `skip`, tried once.
pub fn ensure(engine: &Shared, full: &Source, caches: &Path, skip: &mut HashSet<PatchKey>, mut latest: impl FnMut() -> Option<PipelineSettings>, mut each: impl FnMut(Tried)) {
    let scan = full.extent();
    while let Some(settings) = latest() {
        // The dust is copied from film whose scratches are repaired: theirs are made first.
        if let Some(at) = scratch(caches, &settings, skip) {
            let one = &settings.scratches[at];
            match repaired(engine, full, &settings, at, caches) {
                Ok(made) => made.into_iter().for_each(|key| each(Ok((key, false, (0.0, 0.0))))),
                Err(e) => {
                    for key in one.parts().map(|part| PatchKey::of(&settings, &part)) {
                        skip.insert(key);
                        each(Err((key, e.clone())));
                    }
                }
            }
            continue;
        }
        let cs = &settings.corrections;
        let Some(k) = super::next(cs, &pending(caches, &settings, skip), f64::from(scan.w), f64::from(scan.h)) else { break };
        let made = generated(engine, full, &settings, &cs[k], caches).map_err(|e| (PatchKey::of(&settings, &cs[k]), e));
        if let Err((key, _)) = &made {
            skip.insert(*key);
        }
        each(made);
    }
}

/// The scratch at `at` repaired whole on the decoded scan, over the repairs of those before it, each of its parts' patches
/// written under its reading.
fn repaired(engine: &Shared, full: &Source, settings: &PipelineSettings, at: usize, caches: &Path) -> Result<Vec<PatchKey>, String> {
    let one = &settings.scratches[at];
    let extent = full.extent();
    let size = (f64::from(extent.w), f64::from(extent.h));
    let window = super::scratches::window(one, size).ok_or("a scratch has no path on the scan")?;
    let before = PipelineSettings { scratches: settings.scratches[..at].to_vec(), corrections: Vec::new(), ..settings.clone() };
    let pixels = engine.lock()?.repaired_region(full, &before, window)?;
    let parts = super::scratches::patches(one, size, window, pixels).ok_or("a scratch cannot be measured along its path")?;
    let mut made = Vec::with_capacity(parts.len());
    for part in parts {
        let key = PatchKey::of(settings, &part.correction);
        crate::patches::write(caches, key, part.width, part.height, &part.pixels)?;
        engine.lock()?.forget_patch(key);
        made.push(key);
    }
    Ok(made)
}

/// A correction's patch searched on the decoded scan healed of the other patches made, written under
/// its reading, and the textures its search laid freed, as a run of large strokes would pile them up.
fn generated(engine: &Shared, full: &Source, settings: &PipelineSettings, c: &Correction, caches: &Path) -> Result<Made, String> {
    let (region, size) = engine.lock()?.search_region(full, settings, c)?;
    let patch = super::generate(&region, c, size.0, size.1);
    drop(region);
    let key = PatchKey::of(settings, c);
    crate::patches::write(caches, key, patch.width as u32, patch.height as u32, &patch.pixels)?;
    let mut e = engine.lock()?;
    e.forget_patch(key);
    e.purge();
    Ok((key, patch.fallback, patch.offset))
}
