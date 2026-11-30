//! A digital photo's scans: its preview's made once while its film holds, its full frame's a band at a time.

use super::*;

/// The pixels of a full scan's band: about 20 ms of a loaded M2 Max's GPU, so a render asked meanwhile waits that alone
/// behind it.
const SCAN_BAND: u64 = 1_000_000;

impl Engine {
    /// A digital photo's scan from its preview, and from its full frame when one is given; each made once while the
    /// film's settings hold, in half floats as a decode is. While the scan is held back the preview's stands in for a
    /// full one not yet made, marked provisional, so a gesture or a film lit in its menu renders at the preview's cost.
    /// A full scan is kept by its recipe, Compare's before's beside the after's; the after's, `primary`, takes the build
    /// under way over another's, the before's waiting for its turn.
    pub(super) fn scanned(&mut self, negative: &Negative, settings: &PipelineSettings, full: Option<&Source>, primary: bool) -> Result<(Source, Option<Source>), String> {
        let request = Request { full_width: Some(negative.full_width), ..Request::default() };
        let key = self.scan_key(negative, &negative.preview, settings)?;
        let preview = match &self.fitted.scan {
            Some((kept_key, kept)) if *kept_key == key => kept.clone(),
            _ => {
                let made = match self.fitted.ahead.iter().position(|(k, _)| *k == key) {
                    Some(i) => self.fitted.ahead.remove(i).1,
                    None => {
                        let inputs = inputs_of(&self.patches, &self.custom, settings, negative.seed, Some(&negative.preview));
                        let image = self.pipeline.scan(&mut self.graph, &negative.preview, settings, &request, &inputs).map_err(|e| e.to_string())?;
                        let at = std::time::Instant::now();
                        let made = self.graph.materialise_half_cached(&image, Some(&mut self.fitted.scan_stages)).map_err(|e| e.to_string())?;
                        self.fitted.made += 1;
                        crate::timing::line(&format!("a digital photo's preview scan made, {} px wide, encoded in {:.0} ms", made.extent().w, at.elapsed().as_secs_f64() * 1000.0));
                        made
                    }
                };
                // The scan left stays ahead, so the hand going back finds it made.
                if let Some(left) = self.fitted.scan.replace((key, made.clone())) {
                    self.fitted.keep_ahead(left);
                }
                made
            }
        };
        let Some(full) = full else { return Ok((preview, None)) };
        let key = self.scan_key(negative, full, settings)?;
        if let Some((_, kept)) = self.fitted.full_scans.iter().find(|(k, _)| *k == key) {
            return Ok((preview, Some(kept.clone())));
        }
        // The full scan is made a band at a time while the render thread has nothing else to do (`scan_band`), the
        // preview's standing in meanwhile: a pan or a notch never waits behind a whole frame's scan on the GPU.
        self.fitted.provisional = true;
        let started = match &self.fitted.building {
            None => true,
            Some((k, _)) => *k != key && primary,
        };
        if !self.fitted.held && started {
            let inputs = inputs_of(&self.patches, &self.custom, settings, negative.seed, Some(&negative.preview));
            let image = self.pipeline.scan(&mut self.graph, full, settings, &request, &inputs).map_err(|e| e.to_string())?;
            self.fitted.building = Some((key, self.graph.half_build(&image, SCAN_BAND)));
        }
        Ok((preview, None))
    }

    /// The next band of the digital photo's full scan under way made; whether one is still to come.
    pub fn scan_band(&mut self) -> Result<bool, String> {
        let Some((key, build)) = self.fitted.building.as_mut() else { return Ok(false) };
        let key = *key;
        let Some(made) = self.graph.half_step(build, None).map_err(|e| e.to_string())? else { return Ok(true) };
        self.fitted.building = None;
        self.fitted.made += 1;
        crate::timing::line(&format!("a digital photo's full scan made, {} px wide, a band at a time", made.extent().w));
        let kept = &mut self.fitted.full_scans;
        kept.retain(|(k, _)| *k != key);
        if kept.len() == FULL_SCANS {
            kept.remove(0);
        }
        kept.push((key, made));
        Ok(false)
    }

    /// The key a digital photo's scan of `source` is kept under: its recipe asked for its key alone, so a lookup draws
    /// nothing on the GPU, its halation's glow left a recipe.
    fn scan_key(&mut self, negative: &Negative, source: &Source, settings: &PipelineSettings) -> Result<u64, String> {
        let request = Request { full_width: Some(negative.full_width), ..Request::default() };
        let inputs = Inputs { keyed: true, ..inputs_of(&self.patches, &self.custom, settings, negative.seed, Some(&negative.preview)) };
        Ok(self.pipeline.scan(&mut self.graph, source, settings, &request, &inputs).map_err(|e| e.to_string())?.key())
    }

    /// Whether a digital photo's full scan is under way.
    pub fn scanning(&self) -> bool {
        self.fitted.building.is_some()
    }

    /// The full scan under way let go, its photo left.
    pub fn leave_scan(&mut self) {
        self.fitted.building = None;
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
        let key = self.scan_key(negative, &negative.preview, settings)?;
        self.fitted.photo_of(Image::new(&negative.preview).key());
        if self.fitted.scan.as_ref().is_some_and(|(k, _)| *k == key) || self.fitted.ahead.iter().any(|(k, _)| *k == key) {
            return Ok(None);
        }
        if self.fitted.ahead_build.as_ref().is_none_or(|(k, _)| *k != key) {
            let request = Request { full_width: Some(negative.full_width), ..Request::default() };
            let inputs = inputs_of(&self.patches, &self.custom, settings, negative.seed, Some(&negative.preview));
            let image = self.pipeline.scan(&mut self.graph, &negative.preview, settings, &request, &inputs).map_err(|e| e.to_string())?;
            self.fitted.ahead_build = Some((key, self.graph.half_build(&image, SCAN_BAND)));
        }
        let (_, build) = self.fitted.ahead_build.as_mut().expect("a scan ahead under way");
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
