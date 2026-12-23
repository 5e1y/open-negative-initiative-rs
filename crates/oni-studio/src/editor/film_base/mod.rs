//! The film base's pick, first in the Colour tab: a measured negative roll's bare film, read on one photo for the
//! whole roll. A roll prepared waits on it, armed as each photo opens; Skip lets it go on with the blacks its frames read.

pub mod loupe;

use crate::ds::{self, Told};
use crate::ds::theme::{self, px};
use crate::editor::disc::Disc;
use crate::editor::reader::{self, Reader};
use crate::studio::Studio;
use gpui::{AnyElement, Context, div, prelude::*};
use oni_core::auto::Modes;
use oni_core::balance::Outcome;
use oni_i18n::tr;
use oni_params::Eyes;
use oni_settings::cg::Point;
use oni_settings::frame::RollReference;
use oni_settings::{ConversionMode, PipelineSettings};

/// Its block, laid first in the Colour tab.
pub const BLOCK: &str = oni_i18n::marked("Film Base");
/// The reading a pick runs.
const PICK: &str = "film_base.pick";

/// The pick on the open photo.
#[derive(Default)]
pub struct FilmBase {
    /// A press on the photo reads the bare film.
    pub armed: bool,
    /// The block's fold as the hand or Skip left it on this photo; else it rests folded once the base is picked.
    pub folded: Option<bool>,
}

/// The roll a pick reads for: a measured negative or monochrome roll's, a contact sheet's none.
pub fn reference(s: &PipelineSettings) -> Option<&RollReference> {
    let negative = matches!(s.mode, ConversionMode::Negative | ConversionMode::Monochrome);
    s.roll_reference.as_ref().filter(|_| negative && s.sheet.is_none())
}

/// Whether the photo waits on its roll's bare film before the rest of its tab means anything.
pub fn awaited(s: &PipelineSettings) -> bool {
    reference(s).is_some_and(|r| r.awaiting_base)
}

/// The picker's radius on a scan of `scan` pixels, from `radius` pixels of the measuring copy, its long side `MEASURE_SIDE`.
pub fn on_scan(radius: f64, scan: (f64, f64)) -> f64 {
    let side = scan.0.max(scan.1);
    radius * side / side.min(oni_measure::reader::MEASURE_SIDE).max(1.0)
}

/// The roll rebased on the bare film read as `base`.
fn picked(s: &PipelineSettings, base: [f32; 3]) -> Option<RollReference> {
    reference(s).map(|r| oni_measure::roll::rebased(r, base, s.mode))
}

/// The roll going on with the blacks its frames read, written on every frame so no photo of it waits again.
fn skipped(s: &PipelineSettings) -> Option<RollReference> {
    reference(s).filter(|r| r.awaiting_base).map(|r| RollReference { awaiting_base: false, ..r.clone() })
}

/// The block open while the photo waits on its base, else as the hand `kept` it, else folded once the base is picked.
fn folded(s: &PipelineSettings, kept: Option<bool>) -> bool {
    !awaited(s) && kept.unwrap_or_else(|| reference(s).is_some_and(|r| r.base.is_some()))
}

/// The settings the roll was measured from, which a pick reads on, on the decode the photo's levels apply to: a roll laid
/// through its camera's matrix has its base read there too.
fn start(s: &PipelineSettings) -> PipelineSettings {
    let window = s.geometry.measure_window.unwrap_or(s.geometry.crop);
    let mut start = oni_measure::roll::start(s, s.mode, window, None, s.capture_stops);
    start.camera_channels = s.camera_channels;
    start.inverted_source = false;
    start.rgb_passes = s.rgb_passes.clone();
    start
}

/// The bare film in a disc of `radius` about `at` on the scan.
fn read(path: &str, s: &PipelineSettings, at: Point, radius: f64) -> Option<[f32; 3]> {
    oni_engine::measuring::measurer()?.base(path, &start(s), at, radius)
}

impl Studio {
    /// Its block: PICK FILM BASE on the awaited step's orange, its pick armed shown by the card's ring and the tab
    /// joining it to the key, Skip beside it while the photo waits on it; what it is for, and the picker's size.
    pub fn base_block(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let waits = awaited(self.settings());
        reference(self.settings())?;
        // The bare film is read on one photo's scan: photos open together leave both keys out of reach.
        let (alone, apart) = (!self.together(), tr("Select one photo to pick or skip its film base"));
        let help = match (alone, self.editor.film_base.armed) {
            (false, _) => apart,
            (true, true) => tr("Click on bare film in the photo; Escape lets it go"),
            (true, false) => tr("Pick the bare film on the photo"),
        };
        let pick = ds::cap(format!("mode-{PICK}"), None, tr("PICK FILM BASE"), theme::AWAITED, alone).flex_1().told(help);
        let pick = pick.child(crate::app::mode_rings::mark(crate::app::mode_rings::BASE_KEY));
        let pick = pick.on_click(cx.listener(|this, _e, _w, cx| this.toggle_pick(cx)));
        let skip = waits.then(|| {
            let says = if alone { tr("Go on without the film base: the roll keeps the blacks read off its frames") } else { apart };
            let key = ds::cap(format!("pass-{PICK}"), None, tr("Skip"), theme::KEYCAP, alone).told(says);
            key.on_click(cx.listener(|this, _e, _w, cx| this.skip_base(cx)))
        });
        let note = ds::note(tr("Pick the film base for more accurate blacks across your roll"), false);
        let body = div().flex().flex_col().gap(px(theme::SPACE_SM)).child(ds::plate(std::iter::once(pick).chain(skip))).child(note);
        let fold = (!waits).then(|| (!self.base_folded(), cx.listener(|this, _e, _w, cx| this.fold_base(cx))));
        Some(crate::editor::panel::block_frame(BLOCK, "color", fold, None, body.child(self.disc_row(Disc::Picker, cx))))
    }

    pub fn base_folded(&self) -> bool {
        folded(self.settings(), self.editor.film_base.folded)
    }

    fn fold_base(&mut self, cx: &mut Context<Self>) {
        self.editor.film_base.folded = Some(!self.base_folded());
        cx.notify();
    }

    /// Its key: armed, the next press on the photo reads the bare film; pressed again, it lets go; never over photos
    /// open together.
    pub fn toggle_pick(&mut self, cx: &mut Context<Self>) {
        self.editor.film_base.armed = !self.editor.film_base.armed && !self.together();
        cx.notify();
    }

    /// A press at `at` on the scan: the bare film read there, the roll rebased on it.
    pub fn pick_base(&mut self, at: Point, cx: &mut Context<Self>) {
        let radius = self.prefs.base_radius;
        self.editor.film_base.armed = false;
        crate::app::clicks::press();
        self.settle_roll(oni_i18n::marked("Pick the Film Base"), None, move |path, s| picked(s, read(path, s, at, radius)?), cx);
    }

    /// Skip: the roll goes on with the blacks its frames read, its block folded.
    pub fn skip_base(&mut self, cx: &mut Context<Self>) {
        self.editor.film_base.armed = false;
        if self.together() {
            return;
        }
        self.settle_roll(oni_i18n::marked("Skip the Film Base"), Some(true), |_, s| skipped(s), cx);
    }

    /// The roll `make` finds, with the open photo's balance read on it, both off the interface thread; then laid on every
    /// frame of the roll as one step named `step`, the block left `folded`, if the photo is still open.
    fn settle_roll(
        &mut self,
        step: &'static str,
        folded: Option<bool>,
        make: impl FnOnce(&str, &PipelineSettings) -> Option<RollReference> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        self.editor.reading = Some(PICK);
        cx.notify();
        let (path, s) = (self.path().to_string(), self.settings().clone());
        let (tx, rx) = futures::channel::oneshot::channel();
        let read = move || {
            let laid = make(&path, &s).map(|reference| {
                let based = oni_core::balance::rebased(&reference, &s);
                let outcome = Reader.kept_balance(&path, &based).or_else(|| Reader.balance(&path, &based));
                (reference, outcome)
            });
            let _ = tx.send((path, laid));
        };
        std::thread::Builder::new().name("film base".into()).spawn(read).expect("film base thread");
        cx.spawn(async move |this, cx| {
            let landed = rx.await;
            let _ = this.update(cx, |this, cx| {
                // A reading that died lays nothing, and frees the key.
                this.editor.reading = None;
                let Ok((path, laid)) = landed else { return cx.notify() };
                match laid {
                    Some((reference, outcome)) if this.path() == path => {
                        this.editor.film_base.folded = folded;
                        this.lay_roll(&reference, outcome, step, cx);
                    }
                    Some(_) => {}
                    None => this.notice.tell(tr("Pick the Film Base"), reader::said(tr("Nothing could be read there: click inside the photo, on bare film."))),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The roll laid on every frame, the open photo on the balance read for it, one step.
    fn lay_roll(&mut self, reference: &RollReference, outcome: Option<Outcome>, step: &'static str, cx: &mut Context<Self>) {
        let open = self.path().to_string();
        let default = Modes::current().balance;
        let followed = move |p: &str, s: PipelineSettings| {
            if p == open { oni_core::balance::opened(&s, outcome.as_ref(), default).unwrap_or(s) } else { s }
        };
        self.store.lay_base(oni_core::store::Reach::Measured(reference.id), reference, tr(step), followed);
        self.failure_told(tr(step));
        self.offer();
        self.write_at_rest(cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oni_settings::id::Id;

    fn reference(awaiting: bool) -> RollReference {
        RollReference {
            id: Id::new(),
            stops: [-1.05, -0.05, 1.09],
            black: [0.36, 0.35, 0.32],
            white: [0.72, 0.75, 0.85],
            base: (!awaiting).then_some([0.36, 0.35, 0.32]),
            awaiting_base: awaiting,
            ..Default::default()
        }
    }

    fn on(mode: ConversionMode, reference: RollReference) -> PipelineSettings {
        PipelineSettings { roll_reference: Some(reference), ..PipelineSettings::rest(mode, true) }
    }

    #[test]
    fn a_negative_roll_prepared_without_its_base_waits_on_the_pick() {
        assert!(awaited(&on(ConversionMode::Negative, reference(true))));
        assert!(!awaited(&on(ConversionMode::Negative, reference(false))));
        assert!(super::reference(&on(ConversionMode::Monochrome, reference(true))).is_some());
        // Twin: a slide's roll reads its white, not a bare film.
        assert!(super::reference(&on(ConversionMode::Positive, reference(true))).is_none());
    }

    #[test]
    fn a_base_read_lays_its_roll_rebased_on_it() {
        let s = on(ConversionMode::Negative, reference(true));
        let bare = [0.34, 0.35, 0.30];
        let r = picked(&s, bare).expect("a roll laid");
        assert!(!r.awaiting_base);
        let shifted = [0, 1, 2].map(|c| bare[c] + oni_measure::auto_levels::shift(r.stops[c], s.mode));
        assert_eq!(r.base, Some(shifted));
        assert_eq!(r.black.map(|b| (b * 1e4).round()), shifted.map(|b| (b * 1e4).round()));
        // Twin: another bare film lays another black.
        let other = picked(&s, [0.40, 0.35, 0.30]).expect("a roll laid");
        assert!((other.black[0] - r.black[0]).abs() > 0.05);
    }

    #[test]
    fn the_base_is_read_on_the_roll_measure_never_on_the_photo_own_levels() {
        let read = start(&on(ConversionMode::Negative, reference(true)));
        assert!(read.geometry.measure_window.is_some() && !read.inverted_source);
    }

    #[test]
    fn the_base_is_read_on_the_decode_the_roll_stands_on() {
        let raw = on(ConversionMode::Negative, reference(true));
        assert!(raw.camera_channels && start(&raw).camera_channels);
        // Twin: a roll laid through the camera's matrix, whose base read on the RAW's channels would be another film's.
        assert!(!start(&PipelineSettings { camera_channels: false, ..raw }).camera_channels);
    }

    #[test]
    fn the_block_rests_folded_once_its_base_is_picked() {
        assert!(folded(&on(ConversionMode::Negative, reference(false)), None));
        assert!(!folded(&on(ConversionMode::Negative, reference(true)), Some(true)), "open while the photo waits on it");
        let skipped = RollReference { awaiting_base: false, base: None, ..reference(true) };
        assert!(!folded(&on(ConversionMode::Negative, skipped.clone()), None));
        // Twin: the hand's fold wins once the photo waits no more.
        assert!(folded(&on(ConversionMode::Negative, skipped), Some(true)));
    }

    #[test]
    fn skip_lets_the_roll_go_on_with_the_blacks_its_frames_read() {
        let r = skipped(&on(ConversionMode::Negative, reference(true))).expect("a roll laid");
        assert!(!r.awaiting_base && r.base.is_none());
        assert_eq!(r.black, reference(true).black);
        // Twin: a roll whose base is picked has nothing to skip.
        assert_eq!(skipped(&on(ConversionMode::Negative, reference(false))), None);
    }

    #[test]
    fn the_picker_is_drawn_as_wide_as_the_measuring_copy_reads_it() {
        let side = oni_measure::reader::MEASURE_SIDE;
        let wide = on_scan(4.0, (6000.0, 4000.0));
        assert!((wide - 4.0 * 6000.0 / side).abs() < 1e-9, "{wide}");
        assert_eq!(on_scan(4.0, (1000.0, 700.0)), 4.0);
        // Twin: the radius read as scan pixels draws a disc far narrower than the one the pick averages.
        assert!((wide - 4.0).abs() > 10.0);
    }
}
