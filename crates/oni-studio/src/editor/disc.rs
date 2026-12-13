//! The disc a press reads or a stroke paints, which the person sizes on its rail, with `[` and `]` or with its keys:
//! De-dust's brush and the film base's picker, each kept for every photo and launch.

use crate::ds::rail::{self, Rail};
use crate::editor::panel::own::Own;
use crate::studio::Studio;
use gpui::{Context, Div, MouseButton, MouseDownEvent, prelude::*};

/// What a bracket key moves a disc by, in its pixels.
pub const BRUSH_STEP: f64 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disc {
    /// De-dust's brush, in full-resolution pixels of the scan.
    Brush,
    /// The film base's picker, in pixels of the measuring copy's long side.
    Picker,
}

impl Disc {
    /// Its rail, the studio's own value.
    pub fn id(self) -> &'static str {
        match self {
            Disc::Brush => "dedust.brush",
            Disc::Picker => "base.picker",
        }
    }

    pub fn of(id: &str) -> Option<Disc> {
        [Disc::Brush, Disc::Picker].into_iter().find(|d| d.id() == id)
    }

    fn label(self) -> &'static str {
        match self {
            Disc::Brush => oni_i18n::marked("Brush size"),
            Disc::Picker => oni_i18n::marked("Picker size"),
        }
    }

    /// Its radii the hand picks among, least and most.
    fn sizes(self) -> (f64, f64) {
        match self {
            Disc::Brush => oni_settings::frame::Correction::RADIUS_RANGE,
            Disc::Picker => oni_measure::pipette::RADIUS_RANGE,
        }
    }

    /// Its first radius, which a double click on its rail lays again.
    pub fn rest(self) -> f64 {
        match self {
            Disc::Brush => oni_settings::frame::Correction::DEFAULT_RADIUS,
            Disc::Picker => oni_measure::roll::BASE_RADIUS,
        }
    }

    /// Its radius in pixels, kept for every photo.
    pub fn size(self, prefs: &oni_params::Prefs) -> f64 {
        match self {
            Disc::Brush => prefs.brush,
            Disc::Picker => prefs.base_radius,
        }
    }

    /// Its knob's place along its rail.
    pub fn place(self, prefs: &oni_params::Prefs) -> f32 {
        let (least, most) = self.sizes();
        ((self.size(prefs) - least) / (most - least)).clamp(0.0, 1.0) as f32
    }

    fn radius(self, prefs: &mut oni_params::Prefs) -> &mut f64 {
        match self {
            Disc::Brush => &mut prefs.brush,
            Disc::Picker => &mut prefs.base_radius,
        }
    }
}

impl Studio {
    /// The armed disc grown or shrunk by `by` pixels.
    pub fn resize_brush(&mut self, by: f64, cx: &mut Context<Self>) {
        if let Some(disc) = self.armed().and_then(|a| a.disc()) {
            self.resize_disc(disc, by, cx);
        }
    }

    /// A disc grown or shrunk by `by` pixels within its sizes, kept for every photo and launch.
    pub fn resize_disc(&mut self, disc: Disc, by: f64, cx: &mut Context<Self>) {
        let (least, most) = disc.sizes();
        let radius = disc.radius(&mut self.prefs);
        *radius = (*radius + by).clamp(least, most);
        let key = match disc {
            Disc::Brush => oni_engine::preferences::BRUSH_RADIUS,
            Disc::Picker => oni_measure::roll::BASE_RADIUS_KEY,
        };
        let _ = oni_engine::preferences::Preferences::load(&self.support).set(key, (*radius).into());
        cx.notify();
    }

    /// The disc's rail dragged to `at` of its length.
    pub fn slide_disc(&mut self, disc: Disc, at: f32, cx: &mut Context<Self>) {
        let (least, most) = disc.sizes();
        let radius = *disc.radius(&mut self.prefs);
        self.resize_disc(disc, least + f64::from(at) * (most - least) - radius, cx);
    }

    /// The disc's size on its rail, a pixel a unit of its `−`, `+` and arrows.
    pub fn disc_row(&self, disc: Disc, cx: &Context<Self>) -> Div {
        let (id, r) = (disc.id(), Rail { at: oni_params::Shown::Same(disc.place(&self.prefs)), rest: Vec::new(), levels: Vec::new(), ground: None });
        let track = rail::rail(id, r).on_mouse_down(MouseButton::Left, cx.listener(move |this, e: &MouseDownEvent, _w, cx| this.press_track(id, e, cx)));
        self.own_row(Own::Disc(disc), disc.label(), track, cx)
    }
}
