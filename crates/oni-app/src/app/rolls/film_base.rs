//! The Film Base block: a measured negative's bare film picked in the editor, on the photo, for its whole roll. A roll
//! prepared without it holds the rest of its colour until it is picked or skipped; the block folds on either.

use crate::app::prepare::measure::measuring_start;
use crate::app::prepare::{PICKER, base_radius};
use crate::app::{Ctl, State, with_shell};
use crate::{App, Canvas, PanelState, PanelTab};
use oni_i18n::tr;
use oni_settings::cg::Point;
use oni_settings::frame::RollReference;
use oni_settings::{ConversionMode, PipelineSettings};
use slint::ComponentHandle;
use std::rc::Rc;

/// What the open frame's roll asks of the block.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::app) struct FilmBase {
    /// A measured negative's roll, black and white included: a slide's white and a digital photo's film are not its.
    pub shown: bool,
    /// Prepared without its bare film: every other colour setting waits on it.
    pub awaited: bool,
    pub picked: bool,
}

impl FilmBase {
    pub(in crate::app) fn of(settings: &PipelineSettings) -> FilmBase {
        let negative = matches!(settings.mode, ConversionMode::Negative | ConversionMode::Monochrome);
        let Some(reference) = settings.roll_reference.as_ref().filter(|_| negative && settings.sheet.is_none()) else { return FilmBase::default() };
        FilmBase { shown: true, awaited: reference.awaiting_base, picked: reference.base.is_some() }
    }
}

impl State {
    /// The block folded: on its pick once made, else where the hand left it on this frame.
    fn base_folded(&self, base: FilmBase) -> bool {
        !base.awaited && self.frame.as_ref().and_then(|f| f.base_fold).unwrap_or(base.picked)
    }
}

impl Ctl {
    pub(in crate::app) fn wire_film_base(me: &Rc<Ctl>, window: &crate::MainWindow) {
        let c = me.clone();
        window.global::<PanelState>().on_base_fold_toggled(move |folded| c.base_fold_toggled(folded));
        let c = me.clone();
        window.global::<PanelState>().on_base_arm_toggled(move || c.base_arm_toggled());
        let c = me.clone();
        window.global::<PanelState>().on_base_skipped(move || c.base_skipped());
        let c = me.clone();
        window.global::<Canvas>().on_base_picked(move |x, y| c.base_picked(f64::from(x), f64::from(y)));
        let c = me.clone();
        window.global::<Canvas>().on_base_hover(move |x, y, on| c.base_hover(f64::from(x), f64::from(y), on));
    }

    /// The block, the lock it lays on the rest of the colour, and the canvas's pick while it stands open.
    pub(in crate::app) fn publish_film_base(&self) {
        let Some(w) = self.window() else { return };
        let clear_film = self.clear_film_armed();
        let (base, folded, armed, fraction, radius) = {
            let s = self.state.borrow();
            let base = FilmBase::of(s.store.settings());
            let radius = base_radius(&s);
            let armed = s.frame.as_ref().is_some_and(|f| f.base_armed);
            (base, s.base_folded(base), armed, crate::app::prepare::slider_fraction(&s, PICKER), radius)
        };
        let panel = w.global::<PanelState>();
        panel.set_base_shown(base.shown);
        panel.set_base_awaited(base.awaited);
        panel.set_base_picked(base.picked);
        panel.set_base_folded(folded);
        panel.set_base_armed(armed && base.shown && !folded);
        panel.set_base_uncropped(self.state.borrow().store.settings().geometry.crop != oni_settings::cg::Rect::UNIT);
        panel.set_base_summary(if base.picked { tr("Picked for the whole roll") } else { tr("Not picked") }.into());
        panel.set_base_radius_fraction(fraction);
        panel.set_base_radius_readout(crate::fields::number(radius, 0, false, crate::fields::Unit::Pixels).into());
        let canvas = w.global::<Canvas>();
        // Scratches' own pick of clear film takes the same layer and loupe.
        let picking = clear_film || self.base_picking();
        canvas.set_picking_base(picking);
        if !picking {
            canvas.set_loupe_shown(false);
        }
        if let Some(f) = self.image_frame(false).filter(|_| picking) {
            canvas.set_picture_x(f.0 as f32);
            canvas.set_picture_y(f.1 as f32);
            canvas.set_picture_width(f.2 as f32);
            canvas.set_picture_height(f.3 as f32);
            canvas.set_base_diameter(self.base_diameter(radius).unwrap_or(0.0) as f32);
        }
    }

    /// The film base's pick armed on the photo in the editor's Colour tab: the canvas shows the whole scan meanwhile, as
    /// bare film mostly lies past the crop, between the frames and along the rebate.
    pub(in crate::app) fn base_picking(&self) -> bool {
        let Some(w) = self.window() else { return false };
        let editing = !w.global::<App>().get_gallery() && w.global::<PanelState>().get_tab() == PanelTab::Color;
        let s = self.state.borrow();
        let base = FilmBase::of(s.store.settings());
        editing && base.shown && !s.base_folded(base) && s.frame.as_ref().is_some_and(|f| f.base_armed)
    }

    /// The picker's disc on the canvas: its radius is in pixels of the measuring copy, the scan's long side read at
    /// `MEASURE_SIDE`, laid on the scan as the picture shows it.
    fn base_diameter(&self, radius: f64) -> Option<f64> {
        let frame = self.image_frame(false)?;
        let s = self.state.borrow();
        let placing = s.placing()?;
        let (a, b) = (placing.on_scan(Point::new(0.0, 0.0)), placing.on_scan(Point::new(1.0, 1.0)));
        let (across, down) = ((b.x - a.x).abs().max(1e-6), (b.y - a.y).abs().max(1e-6));
        let scan = (frame.2 / across, frame.3 / down);
        let side = s.negative().map(|n| n.full()).map(|(w, h)| w.max(h)).unwrap_or(oni_measure::reader::MEASURE_SIDE);
        let copy = side.min(oni_measure::reader::MEASURE_SIDE);
        Some(2.0 * radius / copy * scan.0.max(scan.1))
    }

    fn base_fold_toggled(self: &Rc<Self>, folded: bool) {
        if let Some(f) = self.state.borrow_mut().frame.as_mut() {
            f.base_fold = Some(folded);
            f.base_armed = false;
        }
        self.publish_film_base();
        self.request_render();
    }

    /// The key: armed, the photo's next click picks; pressed again, it lets go.
    fn base_arm_toggled(self: &Rc<Self>) {
        if let Some(f) = self.state.borrow_mut().frame.as_mut() {
            f.base_armed = !f.base_armed;
        }
        self.publish_film_base();
        self.request_render();
    }

    /// Escape while a pick is armed, the film base's or the scratches' clear film's, lets it go; whether one was.
    pub(in crate::app) fn base_disarmed(self: &Rc<Self>) -> bool {
        let was = {
            let mut s = self.state.borrow_mut();
            let clear_film = s.scratching.disarm();
            s.frame.as_mut().is_some_and(|f| std::mem::take(&mut f.base_armed)) || clear_film
        };
        if was {
            self.publish_film_base();
            self.publish_dedust();
            self.request_render();
        }
        was
    }

    /// The loupe under the pointer over the picture: the canvas's own pixels about it, its disc the picker's on the
    /// canvas, laid as Prepare's loupe lays the scan's.
    fn base_hover(&self, x: f64, y: f64, on: bool) {
        let Some(w) = self.window() else { return };
        let c = w.global::<Canvas>();
        let over = self.image_frame(false).is_some_and(|f| x >= f.0 && y >= f.1 && x <= f.0 + f.2 && y <= f.1 + f.3);
        let shown = (f64::from(c.get_frame_x()), f64::from(c.get_frame_y()), f64::from(c.get_frame_width()), f64::from(c.get_frame_height()));
        let clip = (c.get_frame_clip_width().max(0) as usize, c.get_frame_clip_height().max(0) as usize);
        let radius = base_radius(&self.state.borrow());
        let disc = self.base_diameter(radius).unwrap_or(0.0).max(1.0);
        if !on || !over || clip.0 == 0 || clip.1 == 0 || shown.2 <= 0.0 {
            c.set_loupe_shown(false);
            return;
        }
        // The disc's pixels on the frame: `loupe` reads them as the radius over this width of display.
        let display = (2.0 * radius * shown.2 / disc).round().max(1.0) as usize;
        let l = crate::app::prepare::loupe((x, y), shown, display, clip, true, radius, None);
        c.set_loupe_shown(true);
        c.set_loupe_x(x as f32);
        c.set_loupe_y(y as f32);
        c.set_loupe_cut(slint::ModelRc::new(slint::VecModel::from(l.cut.to_vec())));
        c.set_loupe_at(slint::ModelRc::new(slint::VecModel::from(l.at.iter().map(|v| *v as f32).collect::<Vec<_>>())));
        c.set_loupe_rings(slint::ModelRc::new(slint::VecModel::from(l.rings.iter().map(|v| *v as f32).collect::<Vec<_>>())));
    }

    /// A click on the picture: the bare film read there off this thread, on the settings the roll was measured from,
    /// then laid on the roll.
    fn base_picked(self: &Rc<Self>, x: f64, y: f64) {
        let Some(f) = self.image_frame(false) else { return };
        let framed = ((x - f.0) / f.2, (y - f.1) / f.3);
        // In Scratches a click picks its clear film, never the film base, left armed in Colour or not.
        let clear_film = self.scratching();
        let armed = if clear_film { self.clear_film_armed() } else { self.state.borrow().frame.as_ref().is_some_and(|f| f.base_armed) };
        if !armed || !(0.0..=1.0).contains(&framed.0) || !(0.0..=1.0).contains(&framed.1) {
            return;
        }
        let job = {
            let s = self.state.borrow();
            let settings = s.store.settings();
            let (Some(path), Some(placing)) = (s.open_path().map(str::to_string), s.placing()) else { return };
            if !clear_film && !FilmBase::of(settings).shown {
                return;
            }
            let unit = placing.on_scan(Point::new(framed.0, framed.1));
            let window = settings.geometry.measure_window.unwrap_or(settings.geometry.crop);
            // A black and white frame is read as one grey: its clear film is read as a colour negative's, each channel its own.
            let film = if clear_film { ConversionMode::Negative } else { settings.mode };
            let mut start = measuring_start(settings, film, window, None, settings.capture_stops, s.roll_stock().as_deref());
            start.rgb_passes = settings.rgb_passes.clone();
            if clear_film {
                // The light this photo's own decode holds, which its scratches are repaired on.
                (start.primaries_converted, start.camera_channels) = (settings.primaries_converted, settings.camera_channels);
            }
            (path, start, unit, base_radius(&s))
        };
        {
            let mut s = self.state.borrow_mut();
            if clear_film {
                s.scratching.disarm();
            } else if let Some(f) = s.frame.as_mut() {
                f.base_armed = false;
            }
        }
        if let Some(w) = self.window() {
            w.global::<crate::Clicks>().invoke_press();
        }
        self.publish_film_base();
        self.publish_dedust();
        self.request_render();
        std::thread::spawn(move || {
            let (path, start, unit, radius) = job;
            let picked = crate::measuring::measurer().and_then(|m| m.base(&path, &start, unit, radius));
            with_shell(move |c| if clear_film { c.clear_film_read(&path, &start, picked) } else { c.base_read(&path, picked) });
        });
    }

    /// The bare film read: every frame of the roll on its reference picked and the open photo's balance read on the roll
    /// the pick leaves, its choice following it in the same undoable step; the others read theirs as they open.
    fn base_read(self: &Rc<Self>, path: &str, picked: Option<[f32; 3]>) {
        let (reference, members, live) = {
            let mut s = self.state.borrow_mut();
            if s.open_path() != Some(path) {
                return;
            }
            let settings = s.store.settings().clone();
            let Some(reference) = settings.roll_reference.clone() else { return };
            let Some(picked) = picked else {
                drop(s);
                return self.told(tr("Pick the Film Base"), tr("Nothing could be read there: click inside the photo, on bare film."));
            };
            let based = oni_measure::roll::rebased(&reference, picked, settings.mode);
            let members: Vec<String> = s.store.measured_with(reference.id).into_iter().collect();
            (based, members, settings)
        };
        self.lay_base((reference, members, path.to_string(), live), tr("Pick the Film Base"));
    }

    /// Skip: the roll goes on without its bare film, its blacks as its frames read them, written on every frame so no
    /// photo of it waits again; the block folds, its pick still offered.
    fn base_skipped(self: &Rc<Self>) {
        let job = {
            let mut s = self.state.borrow_mut();
            let settings = s.store.settings().clone();
            let (Some(open), Some(reference)) = (s.open_path().map(str::to_string), settings.roll_reference.clone()) else { return };
            if !FilmBase::of(&settings).awaited {
                return;
            }
            let members: Vec<String> = s.store.measured_with(reference.id).into_iter().collect();
            // Skip lets an armed pick go, as a pick does: the canvas shows the crop again.
            if let Some(f) = s.frame.as_mut() {
                f.base_armed = false;
            }
            (RollReference { awaiting_base: false, ..reference }, members, open, settings)
        };
        self.publish_film_base();
        self.request_render();
        self.lay_base(job, tr("Skip the Film Base"));
    }

    /// `reference` laid on the roll once the open photo's balance is read on it, off this thread.
    fn lay_base(self: &Rc<Self>, (reference, members, open, live): (RollReference, Vec<String>, String, PipelineSettings), label: &'static str) {
        std::thread::spawn(move || {
            let based = oni_core::balance::rebased(&reference, &live);
            let outcome = crate::measuring::kept(&open, &based).or_else(|| crate::measuring::measured(&open, &based));
            with_shell(move |c| c.base_laid(&reference, &members, &open, outcome, label));
        });
    }

    /// The base picked or passed laid on the roll, the open photo on the balance read for it, one step, and the block
    /// folded on it.
    fn base_laid(self: &Rc<Self>, reference: &RollReference, members: &[String], open: &str, outcome: Option<oni_core::balance::Outcome>, label: &str) {
        let default = self.automatic_modes().balance;
        let (opened, outcome) = (open.to_string(), outcome.clone());
        let followed = move |p: &str, s: PipelineSettings| if p == opened { oni_core::balance::opened(&s, outcome.as_ref(), default).unwrap_or(s) } else { s };
        self.gesture_as(label, members, |store| store.lay_base(reference, label, followed));
        if let Some(f) = self.state.borrow_mut().frame.as_mut() {
            f.base_fold = reference.base.is_none().then_some(true);
        }
        self.publish_film_base();
    }
}
