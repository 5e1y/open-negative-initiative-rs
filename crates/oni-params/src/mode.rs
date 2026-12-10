//! Every mode of the editor as one module: a way the canvas takes the hand for a while, armed from its key and let go
//! by its key again or Escape, or armed while its tab shows. A mode holds where its key sits, when the photo offers it
//! or waits on it, what the hand does on the photo, what that gesture reads through the host's eyes and what it lays.

mod crop;
mod dedust;
mod film_base;
mod window;

pub use crop::Crop;
pub use dedust::DeDust;
pub use film_base::FilmBase;
pub use window::{WINDOW, Window};

use crate::{Eyes, Prefs, Tab};
use oni_settings::PipelineSettings;
use oni_settings::cg::{Point, Rect};
use oni_settings::frame::RollReference;
use oni_settings::geometry::Placing;
use oni_settings::geometry::handles::Handle;

/// What the hand does on the photo while a mode is armed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    /// A press reads where it lands.
    Press,
    /// A stroke, from the press to the release.
    Stroke,
    /// The handles of the frame it draws, dragged; armed while its tab shows, over the photo shown whole.
    Frame,
}

/// A choice beside a mode's frame: its label, English, which is also its key, whether the photo holds it, the block
/// it stands in, none for the mode's own, and whether it arms the mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub label: &'static str,
    pub on: bool,
    pub section: Option<&'static str>,
    /// Pressed, it arms its mode, laying what `choose` lays, or lets it go; its label while the mode is armed.
    pub arms: Option<&'static str>,
    /// What a press does, shown under the pointer; empty where the label says it.
    pub tip: &'static str,
}

/// A gesture on the photo: its points on the scan in fractions, before any crop or turn, and the scan's size in pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Gesture {
    pub points: Vec<Point>,
    pub scan: (f64, f64),
}

/// What a gesture read.
#[derive(Clone, Debug, PartialEq)]
pub enum Picked {
    /// The bare film's transmission, per channel, on the decode the roll is read on.
    Base([f32; 3]),
    /// A stroke of the brush, its radius in full-resolution pixels.
    Stroke(Gesture, f64),
}

/// What a mode lays.
#[derive(Clone, Debug, PartialEq)]
pub enum Laying {
    /// A reference laid on every frame of its roll, each frame rebased on it, the open photo's balance read again on it.
    Roll(RollReference),
    /// The open photo's settings, one step.
    Photo(Box<PipelineSettings>),
}

/// The disc a mode reads or paints under the hand, which the person sizes: De-dust's brush, the film base's picker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disc {
    Brush,
    Picker,
}

impl Disc {
    /// Its slider's label, English.
    pub fn label(self) -> &'static str {
        match self {
            Disc::Brush => oni_i18n::marked("Brush size"),
            Disc::Picker => oni_i18n::marked("Picker size"),
        }
    }

    /// Its radii the hand picks among, least and most, and the one a double click lays.
    pub fn sizes(self) -> (f64, f64, f64) {
        match self {
            Disc::Brush => {
                let (least, most) = oni_settings::frame::Correction::RADIUS_RANGE;
                (least, most, oni_settings::frame::Correction::DEFAULT_RADIUS)
            }
            Disc::Picker => (oni_measure::pipette::RADIUS_RANGE.0, oni_measure::pipette::RADIUS_RANGE.1, oni_measure::roll::BASE_RADIUS),
        }
    }

    /// Its radius among the preferences.
    pub fn radius(self, prefs: &mut Prefs) -> &mut f64 {
        match self {
            Disc::Brush => &mut prefs.brush,
            Disc::Picker => &mut prefs.base_radius,
        }
    }
}

pub trait Mode: Sync {
    /// Stable key, never shown.
    fn id(&self) -> &'static str;
    /// The key's label, English; the screen translates it.
    fn label(&self) -> &'static str;
    /// What the hand does while it is armed.
    fn hint(&self) -> &'static str;
    /// What its block says of it at rest, under its keys, when it says more than its hint.
    fn note(&self) -> Option<&'static str> {
        None
    }
    /// The name of the step a reading lays.
    fn step(&self) -> &'static str;
    /// Told when a gesture read nothing.
    fn missed(&self) -> &'static str;
    fn tab(&self) -> Tab;
    /// The block its key sits in, English, laid first in its tab.
    fn block(&self) -> &'static str;
    /// Whether the open photo offers it.
    fn offered(&self, s: &PipelineSettings) -> bool;
    /// Whether the photo waits on it before the rest of its tab means anything: armed as the photo opens.
    fn awaited(&self, _s: &PipelineSettings) -> bool {
        false
    }
    fn hand(&self) -> Hand {
        Hand::Press
    }
    /// Whether it stays armed once its gesture is laid, for the next.
    fn stays(&self) -> bool {
        false
    }
    /// Where its block rests on this photo when the photo decides it rather than the person's folds: `Some(folded)`.
    fn folds(&self, _s: &PipelineSettings) -> Option<bool> {
        None
    }
    /// The brush drawn under the pointer, its radius in full-resolution pixels of the scan, whose size is `scan`.
    fn brush(&self, _prefs: Prefs, _scan: (f64, f64)) -> Option<f64> {
        None
    }
    /// The loupe shown under the pointer while it is armed, the canvas's own pixels about it, and what it asks above it.
    fn loupe(&self) -> Option<&'static str> {
        None
    }
    /// Its finder's key, English, `None` when it carries none: a reading of the framed frame at full resolution.
    fn finder(&self) -> Option<&'static str> {
        None
    }
    /// What its finder reads on `framed`, `width` pixels wide, whose scan `placing` maps back.
    fn find(&self, _framed: &[[f32; 4]], _width: usize, _s: &PipelineSettings, _placing: &Placing) -> Option<Box<dyn Found>> {
        None
    }
    /// How many entries it laid on the photo, listed under its key.
    fn laid(&self, _s: &PipelineSettings) -> usize {
        0
    }
    /// An entry's label in that list, English, `{n}` its number from one.
    fn laid_label(&self) -> &'static str {
        ""
    }
    /// The photo with its entry `i` taken away.
    fn unlay(&self, _s: &PipelineSettings, _i: usize) -> Option<PipelineSettings> {
        None
    }
    /// The disc the person sizes for it.
    fn disc(&self) -> Option<Disc> {
        None
    }
    /// A gesture on the photo, read off the interface thread.
    fn read(&self, eyes: &dyn Eyes, path: &str, s: &PipelineSettings, gesture: &Gesture, prefs: Prefs) -> Option<Picked>;
    /// What a reading lays on the photo as it stands.
    fn lay(&self, picked: &Picked, s: &PipelineSettings) -> Option<Laying>;
    /// What its pass key lays while the photo waits on it: the photo going on without it.
    fn passed(&self, _s: &PipelineSettings) -> Option<Laying> {
        None
    }
    /// The label of its pass key, English.
    fn pass_label(&self) -> &'static str {
        oni_i18n::marked("Skip")
    }
    /// The name of the step its pass key lays.
    fn pass_step(&self) -> &'static str {
        oni_i18n::marked("Skip")
    }
    /// The frame it draws over the photo shown whole, in the upright photo's fractions, origin bottom left.
    fn frame(&self, _s: &PipelineSettings) -> Option<Rect> {
        None
    }
    /// The photo with its frame's `handle` dragged to `proposed`, on a scan of `scan` pixels; none when nothing moves.
    fn framed(&self, _s: &PipelineSettings, _handle: Handle, _proposed: Rect, _scan: (f64, f64)) -> Option<PipelineSettings> {
        None
    }
    /// Its choices beside the frame, row by row.
    fn choices(&self, _s: &PipelineSettings) -> Vec<Vec<Choice>> {
        Vec::new()
    }
    /// The blocks of its tab past its own that some of its choices stand in, laid after the parameters' blocks.
    fn sections(&self) -> &'static [&'static str] {
        &[]
    }
    /// The photo with the choice labelled `label` laid, on a scan of `scan` pixels.
    fn choose(&self, _s: &PipelineSettings, _label: &str, _scan: (f64, f64)) -> Option<PipelineSettings> {
        None
    }

    /// What a Reset of `block` lays of this mode's own, none while the photo stands at its rest there.
    fn rest(&self, _s: &PipelineSettings, _block: &str) -> Option<PipelineSettings> {
        None
    }
}

/// What a finder read on a photo: its finds at each Sensitivity, from 0 to 1, and the photo with them laid.
pub trait Found: Send {
    fn count(&self, sensitivity: f32) -> usize;
    /// Each find's bounds on the framed frame, in fractions: left, top, width, height.
    fn rings(&self, sensitivity: f32) -> Vec<[f64; 4]>;
    /// The photo with what it finds at `sensitivity` laid, as one step.
    fn lay(&self, sensitivity: f32, s: &PipelineSettings) -> PipelineSettings;
    /// What the finder reads at `sensitivity` over the framed frame, the rest under a veil; none for a finder showing none.
    fn veil(&self, _sensitivity: f32) -> Option<Veil<'_>> {
        None
    }
}

/// A finder's map over the framed frame: each texel clear once `notch` reaches it, veiled before.
pub struct Veil<'a> {
    pub width: u32,
    pub height: u32,
    pub texels: &'a [u8],
    pub notch: u32,
}

static MODES: [&dyn Mode; 4] = [&FilmBase, &Crop, &Window, &DeDust];

/// Every mode, in the panel's order.
pub fn all() -> &'static [&'static dyn Mode] {
    &MODES
}

pub fn get(id: &str) -> Option<&'static dyn Mode> {
    all().iter().copied().find(|m| m.id() == id)
}

/// The modes whose keys sit in `block` of `tab`.
pub fn in_block(tab: Tab, block: &str) -> impl Iterator<Item = &'static dyn Mode> {
    all().iter().copied().filter(move |m| m.tab() == tab && m.block() == block)
}

/// The mode armed while `tab` shows.
pub fn riding(tab: Tab) -> Option<&'static dyn Mode> {
    all().iter().copied().find(|m| tab.is_tool() && m.tab() == tab)
}

#[cfg(test)]
mod tests;
