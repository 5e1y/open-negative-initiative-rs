//! What the canvas asks: the view, where the picture lands, and the renderer a worker drives.

use super::*;

/// What the canvas shows: the viewport over its drawable surface, and the frame's full-resolution
/// pixels once built, which a zoom past the preview's ratio reads instead of a stretched preview.
#[derive(Clone)]
pub struct View {
    pub viewport: crate::viewport::Viewport,
    /// The canvas, in drawable pixels.
    pub size: (f64, f64),
    pub full: Option<Source>,
    /// A hand is moving the view: it is rendered lighter, the sharp render following once it stops.
    pub coarse: bool,
}

/// Where a render sits on the canvas, in drawable pixels, and what it covers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// The displayed image's size in full-resolution pixels, which the viewport reasons on.
    pub full: (f64, f64),
    /// The framing it was rendered under, which tells where a click on it lies on the scan; none on a sheet of several.
    pub geometry: Option<oni_settings::frame::Geometry>,
    /// The render holds the whole image, so its histogram is the picture's.
    pub whole: bool,
    pub at_full_resolution: bool,
}

/// What the render thread asks of the engine; a check stands in its own to watch the slot.
pub trait Renderer: Send {
    /// The render kept on the GPU for the display kernel, the view's region when given.
    fn resident(&mut self, negative: &Negative, settings: &PipelineSettings, view: Option<&View>) -> Result<(Source, Option<Placed>), String>;

    /// The levels' and manual curves' input distributions, those `wanted` alone; `None` where nothing measures.
    fn inputs(&mut self, _negative: &Negative, _settings: &PipelineSettings, _held: bool, _wanted: [bool; 2]) -> Option<InputHistograms> {
        None
    }

    /// Compare's before on `reference`, the same source while what it reads holds; `None` drops it.
    fn before(&mut self, _negative: &Negative, _reference: Option<&PipelineSettings>, _view: Option<&View>) -> Option<Source> {
        None
    }

    /// The whole picture at the histogram's size, the same source while what it reads holds; `None`
    /// where nothing counts.
    fn counted(&mut self, _negative: &Negative, _settings: &PipelineSettings) -> Option<Source> {
        None
    }

    /// The print's zones on the histogram's picture, read on `screen`; `None` where nothing measures.
    fn zones(&mut self, _negative: &Negative, _settings: &PipelineSettings, _screen: crate::display::Screen) -> Option<Arc<crate::zones::Zoned>> {
        None
    }

    /// Returns once the GPU has run all this renderer handed it; one with no GPU of its own waits on none.
    fn ran(&mut self) {}

    /// Whether the next render holds a digital photo's full scan back for a rest, as every render but a rest's does.
    fn hold_scan(&mut self, _held: bool) {}

    /// Whether the last render stood a digital photo's preview scan in for the full one it waits for.
    fn provisional(&mut self) -> bool {
        false
    }

    /// The next band of a digital photo's preview scan on `settings` made ahead of the hand: `None` where none is to
    /// make, else whether bands remain.
    fn preload_band(&mut self, _negative: &Negative, _settings: &PipelineSettings) -> Option<bool> {
        None
    }

    /// Whether a digital photo's full scan is under way, a band at a time.
    fn scanning(&mut self) -> bool {
        false
    }

    /// The full scan under way let go, its photo left.
    fn leave_scan(&mut self) {}

    /// The next band of the full scan under way made; whether one is still to come.
    fn scan_band(&mut self) -> bool {
        false
    }
}

impl Renderer for Shared {
    fn resident(&mut self, negative: &Negative, settings: &PipelineSettings, view: Option<&View>) -> Result<(Source, Option<Placed>), String> {
        self.lock().and_then(|mut e| e.resident(negative, settings, view))
    }

    fn hold_scan(&mut self, held: bool) {
        if let Ok(mut e) = self.lock() {
            e.hold_scan(held);
        }
    }

    fn provisional(&mut self) -> bool {
        self.lock().is_ok_and(|e| e.provisional())
    }

    fn preload_band(&mut self, negative: &Negative, settings: &PipelineSettings) -> Option<bool> {
        self.lock().ok().and_then(|mut e| e.preload_band(negative, settings).ok()).flatten()
    }

    fn scanning(&mut self) -> bool {
        self.lock().is_ok_and(|e| e.scanning())
    }

    fn leave_scan(&mut self) {
        if let Ok(mut e) = self.lock() {
            e.leave_scan();
        }
    }

    fn scan_band(&mut self) -> bool {
        self.lock().ok().and_then(|mut e| e.scan_band().ok()).unwrap_or(false)
    }

    fn inputs(&mut self, negative: &Negative, settings: &PipelineSettings, held: bool, wanted: [bool; 2]) -> Option<InputHistograms> {
        self.lock().ok()?.inputs(negative, settings, held, wanted)
    }

    fn before(&mut self, negative: &Negative, reference: Option<&PipelineSettings>, view: Option<&View>) -> Option<Source> {
        self.lock().ok()?.before(negative, reference, view).ok().flatten()
    }

    fn counted(&mut self, negative: &Negative, settings: &PipelineSettings) -> Option<Source> {
        self.lock().ok()?.counted(negative, settings).ok()
    }

    fn zones(&mut self, negative: &Negative, settings: &PipelineSettings, screen: crate::display::Screen) -> Option<Arc<crate::zones::Zoned>> {
        let zoned = self.lock().and_then(|mut e| e.zones(negative, settings, screen));
        zoned.inspect_err(|e| crate::timing::line(&format!("the zones not measured: {e}"))).ok()
    }

    fn ran(&mut self) {
        Shared::ran(self);
    }
}

impl Shared {
    /// Returns once the GPU has run all the engine handed it, the engine let go meanwhile: a render thread
    /// that waits so never queues a render behind the last, which the window's frames would wait behind.
    pub fn ran(&self) {
        let Some((device, index)) = self.lock().ok().and_then(|e| e.graph.last_submission()) else { return };
        if let Err(e) = oni_graph::ran(&device, &index) {
            static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if !SAID.swap(true, std::sync::atomic::Ordering::Relaxed) {
                crate::timing::line(&format!("the renders wait on the GPU no more: {e}"));
            }
        }
    }
}
