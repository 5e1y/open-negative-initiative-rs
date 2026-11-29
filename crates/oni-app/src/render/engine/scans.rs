//! A digital photo's scans: its preview's made once while its film holds, its full frame's a band at a time.

use super::*;

/// The pixels of a full scan's band: about 20 ms of a loaded M2 Max's GPU, so a render asked meanwhile waits that alone
/// behind it.
const SCAN_BAND: u64 = 1_000_000;

impl Engine {
    /// A digital photo's scan from its preview, and from its full frame when one is given; each made once while the
    /// film's settings hold, in half floats as a decode is. While the scan is held back the preview's stands in for a
    /// full one not yet made, marked provisional, so a gesture or a film lit in its menu renders at the preview's cost.
    pub(super) fn scanned(&mut self, negative: &Negative, settings: &PipelineSettings, full: Option<&Source>) -> Result<(Source, Option<Source>), String> {
        let request = Request { full_width: Some(negative.full_width), ..Request::default() };
        let inputs = inputs_of(&self.patches, &self.custom, settings, negative.seed, Some(&negative.preview));
        let image = self.pipeline.scan(&mut self.graph, &negative.preview, settings, &request, &inputs).map_err(|e| e.to_string())?;
        let preview = match &self.fitted.scan {
            Some((key, kept)) if *key == image.key() => kept.clone(),
            _ => {
                let made = match self.fitted.ahead.iter().position(|(k, _)| *k == image.key()) {
                    Some(i) => self.fitted.ahead.remove(i).1,
                    None => {
                        let at = std::time::Instant::now();
                        let made = self.graph.materialise_half_cached(&image, Some(&mut self.fitted.scan_stages)).map_err(|e| e.to_string())?;
                        self.fitted.made += 1;
                        crate::timing::line(&format!("a digital photo's preview scan made, {} px wide, encoded in {:.0} ms", made.extent().w, at.elapsed().as_secs_f64() * 1000.0));
                        made
                    }
                };
                // The scan left stays ahead, so the hand going back finds it made.
                if let Some(left) = self.fitted.scan.replace((image.key(), made.clone())) {
                    self.fitted.keep_ahead(left);
                }
                // A film's settings moved: the full scan kept or under way is no longer this film's.
                self.fitted.full_scan = None;
                self.fitted.building = None;
                made
            }
        };
        let Some(full) = full else { return Ok((preview, None)) };
        let image = self.pipeline.scan(&mut self.graph, full, settings, &request, &inputs).map_err(|e| e.to_string())?;
        if let Some((key, kept)) = &self.fitted.full_scan
            && *key == image.key()
        {
            return Ok((preview, Some(kept.clone())));
        }
        // The full scan is made a band at a time while the render thread has nothing else to do (`scan_band`), the
        // preview's standing in meanwhile: a pan or a notch never waits behind a whole frame's scan on the GPU.
        self.fitted.provisional = true;
        if !self.fitted.held && self.fitted.building.as_ref().is_none_or(|b| b.key() != image.key()) {
            // The last full scan goes before the next is made: two would hold twice a full frame.
            self.fitted.full_scan = None;
            self.fitted.building = Some(self.graph.half_build(&image, SCAN_BAND));
        }
        Ok((preview, None))
    }

    /// The next band of the digital photo's full scan under way made; whether one is still to come.
    pub fn scan_band(&mut self) -> Result<bool, String> {
        let Some(build) = self.fitted.building.as_mut() else { return Ok(false) };
        let Some(made) = self.graph.half_step(build, None).map_err(|e| e.to_string())? else { return Ok(true) };
        let key = build.key();
        self.fitted.building = None;
        self.fitted.made += 1;
        crate::timing::line(&format!("a digital photo's full scan made, {} px wide, a band at a time", made.extent().w));
        self.fitted.full_scan = Some((key, made));
        Ok(false)
    }

    /// Whether a digital photo's full scan is under way.
    pub fn scanning(&self) -> bool {
        self.fitted.building.is_some()
    }

    /// A digital photo's preview scan on `settings` made ahead of the hand, as a render would make it; false where
    /// it is already made or the photo is no digital one.
    pub fn preload(&mut self, negative: &Negative, settings: &PipelineSettings) -> Result<bool, String> {
        loop {
            match self.preload_band(negative, settings)? {
                None => return Ok(false),
                Some(true) => {}
                Some(false) => return Ok(true),
            }
        }
    }

    /// The next band of `preload`'s scan, so a job taken meanwhile waits behind one band alone: `None` where none is
    /// to make, else whether bands remain.
    pub fn preload_band(&mut self, negative: &Negative, settings: &PipelineSettings) -> Result<Option<bool>, String> {
        if settings.film().is_none() {
            return Ok(None);
        }
        let request = Request { full_width: Some(negative.full_width), ..Request::default() };
        let inputs = inputs_of(&self.patches, &self.custom, settings, negative.seed, Some(&negative.preview));
        let image = self.pipeline.scan(&mut self.graph, &negative.preview, settings, &request, &inputs).map_err(|e| e.to_string())?;
        let key = image.key();
        self.fitted.ahead_of(Image::new(&negative.preview).key());
        if self.fitted.scan.as_ref().is_some_and(|(k, _)| *k == key) || self.fitted.ahead.iter().any(|(k, _)| *k == key) {
            return Ok(None);
        }
        if self.fitted.ahead_build.as_ref().is_none_or(|b| b.key() != key) {
            self.fitted.ahead_build = Some(self.graph.half_build(&image, SCAN_BAND));
        }
        let build = self.fitted.ahead_build.as_mut().expect("a scan ahead under way");
        let Some(made) = self.graph.half_step(build, None).map_err(|e| e.to_string())? else { return Ok(Some(true)) };
        self.fitted.ahead_build = None;
        self.fitted.keep_ahead((key, made));
        Ok(Some(false))
    }

    /// Whether the next render holds a digital photo's full scan back for a rest; a render's own when none runs it.
    pub fn hold_scan(&mut self, held: bool) {
        self.fitted.held = held;
    }

    /// The digital photos' scans the canvas has made, preview and full, ahead of the hand left out.
    pub fn scans_made(&self) -> u32 {
        self.fitted.made
    }

    /// Whether the last render read the preview's scan in place of a full one it waits for.
    pub fn provisional(&self) -> bool {
        self.fitted.provisional
    }
}
