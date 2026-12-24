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
pub(crate) type Tried = Result<Made, (PatchKey, String)>;

/// The corrections of `s` holding a stroke whose patch is neither in `caches` nor in `skip`.
pub fn pending(caches: &Path, s: &PipelineSettings, skip: &HashSet<PatchKey>) -> Vec<usize> {
    let key = PatchKey::under(s);
    (0..s.corrections.len()).filter(|&i| !s.corrections[i].stroke.is_empty() && !skip.contains(&key(&s.corrections[i])) && !crate::patches::file(caches, key(&s.corrections[i])).exists()).collect()
}

/// `pending` for a screen that reads the scan reduced: those with no patch at all, whatever decode it was cut on.
pub fn pending_reduced(caches: &Path, s: &PipelineSettings, skip: &HashSet<PatchKey>) -> Vec<usize> {
    let key = PatchKey::under(s);
    let mut lacking = pending(caches, s, skip);
    lacking.retain(|&i| !crate::patches::reduced_file(caches, key(&s.corrections[i])).exists());
    lacking
}

/// Each pending correction of the settings `latest` gives, read again before each patch, made on `full`
/// in the order `next` picks, until none is left or `latest` gives none; one failed joins `skip`, tried once.
pub fn ensure(engine: &Shared, full: &Source, caches: &Path, skip: &mut HashSet<PatchKey>, latest: impl FnMut() -> Option<PipelineSettings>, each: impl FnMut(Tried)) {
    ensured(engine, (full, 1.0), caches, skip, latest, each);
}

/// `ensure` on `scan`, the decode reduced to `at`, which a screen reads in place of the whole one: its patches stand until
/// `ensure` makes the whole decode's from the same places.
pub fn ensure_reduced(engine: &Shared, (scan, at): (&Source, f64), caches: &Path, skip: &mut HashSet<PatchKey>, latest: impl FnMut() -> Option<PipelineSettings>, each: impl FnMut(Tried)) {
    ensured(engine, (scan, at), caches, skip, latest, each);
}

fn ensured(engine: &Shared, (scan, at): (&Source, f64), caches: &Path, skip: &mut HashSet<PatchKey>, mut latest: impl FnMut() -> Option<PipelineSettings>, mut each: impl FnMut(Tried)) {
    let size = scan.extent();
    let lacking = if at < 1.0 { pending_reduced } else { pending };
    while let Some(settings) = latest() {
        let cs = &settings.corrections;
        let on_scan: Vec<_> = cs.iter().map(|c| c.reduced(at)).collect();
        let Some(k) = super::next(&on_scan, &lacking(caches, &settings, skip), f64::from(size.w), f64::from(size.h), at) else { break };
        let made = generated(engine, (scan, at), &settings, &cs[k], caches).map_err(|e| (PatchKey::of(&settings, &cs[k]), e));
        if let Err((key, _)) = &made {
            skip.insert(*key);
        }
        each(made);
    }
}

/// A correction's patch searched on the scan healed of the other patches made, or copied from where a reduced decode's was,
/// written under its reading, and the textures its search laid freed, as a run of large strokes would pile them up.
fn generated(engine: &Shared, (scan, at): (&Source, f64), settings: &PipelineSettings, c: &Correction, caches: &Path) -> Result<Made, String> {
    let key = PatchKey::of(settings, c);
    let here = c.reduced(at);
    let known = (at == 1.0).then(|| crate::patches::copied_from(caches, key)).flatten();
    let patch = match known {
        Some(from) => {
            let (region, size) = engine.lock()?.healed_region(scan, at, settings, c, |c, w, h| super::copy_window(c, w, h, from))?;
            super::copied_from(&region, &here, size.0, size.1, from)
        }
        None => {
            let (region, size) = engine.lock()?.healed_region(scan, at, settings, c, |c, w, h| super::search_window(c, w, h, at))?;
            super::generate_on(&region, &here, size.0, size.1, at)
        }
    };
    let (width, height) = (patch.width as u32, patch.height as u32);
    if at < 1.0 {
        let from = (!patch.fallback).then_some(patch.offset);
        crate::patches::write_reduced(caches, key, &oni_pipeline::resident::Patch { width, height, pixels: patch.pixels, at }, from)?;
    } else {
        crate::patches::write(caches, key, width, height, &patch.pixels)?;
    }
    let mut e = engine.lock()?;
    e.forget_patch(key);
    e.purge();
    Ok((key, patch.fallback, patch.offset))
}
