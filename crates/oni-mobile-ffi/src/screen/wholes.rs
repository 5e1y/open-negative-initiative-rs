//! The open photo's half decode, made once whoever asks it: a view past the preview, a dust patch or a search for dust.

use super::*;

/// The half decode a view past the preview, a patch and a search for dust read, about 8 bytes a pixel: one photo's.
#[derive(Clone)]
pub(crate) struct Wholes {
    pub(super) kept: Whole,
    /// Held while one is made, so two callers never decode the same photo.
    pub(super) making: Arc<Mutex<()>>,
    pub(super) engine: Shared,
}

impl Wholes {
    /// The photo at `path` as `reading` reads it, decoded unless it is kept; none, and none kept, once it is not `wanted`.
    pub fn of(&self, path: &str, reading: &Reading, wanted: impl Fn() -> bool) -> Result<Option<Source>, String> {
        let _making = self.making.lock().unwrap_or_else(PoisonError::into_inner);
        let kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner).as_ref().filter(|(p, r, _)| p == path && r == reading).map(|(.., s)| s.clone());
        if kept.is_some() || !wanted() {
            return Ok(kept);
        }
        // LibRaw's half size, the opening's own decode read back from the disk: the phone never demosaics a whole frame.
        let full = self.engine.full(render::decode_for(Path::new(path), reading.clone(), oni_decode::HALF)?)?;
        // Checked under the lock `release` takes, so a photo left while this one built is never kept.
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        if !wanted() {
            return Ok(None);
        }
        *kept = Some((path.to_string(), reading.clone(), full.clone()));
        Ok(Some(full))
    }
}

/// The full resolution a view reads past its preview, built one at a time; the last job is then asked again sharp, never
/// the job that began the build.
pub(super) fn build_wholes(building: &Latest<Job>, wholes: &Wholes, asked: &Latest<Job>, (canvas, last): (&Mutex<Option<Canvas>>, &Mutex<Option<Job>>), short: &AtomicBool) {
    // A photo left, or a screen gone, wants no full resolution.
    let wanted =
        |path: &str| canvas.lock().unwrap_or_else(PoisonError::into_inner).is_some() && last.lock().is_ok_and(|l| l.as_ref().is_some_and(|j| *j.path == *path));
    loop {
        let Taken::Value(job) = building.take(None) else {
            continue;
        };
        if !wanted(&job.path) || !matches!(wholes.of(&job.path, &Reading::of(&job.settings), || wanted(&job.path)), Ok(Some(_))) {
            continue;
        }
        // Built ahead of any need, it changes no pixel shown. A finger still down asks again sharp when it lifts.
        let sharp = last.lock().ok().and_then(|l| l.clone()).filter(|j| !j.coarse && short.load(Ordering::Acquire));
        if let Some(job) = sharp.filter(|_| !asked.waiting()) {
            asked.put(job);
        }
    }
}
