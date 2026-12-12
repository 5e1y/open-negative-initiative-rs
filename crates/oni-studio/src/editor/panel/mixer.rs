//! The Colour Mixer: the wheel of eight bands, a tab per band showing its swatch, and the chosen
//! band's hue, saturation and luminance on three sliders.

use crate::editor::panel::plots::{Held, SIDE, TRACKS, local, wheel};
use crate::ds::plot::{self, Disc, Stroke};
use crate::studio::Studio;
use crate::ds::theme::{self, c, px};
use crate::ds;
use crate::ds::geom;
use crate::ds::rail;
use crate::editor::histogram::screen;
use ds::Told;
use gpui::{AnyElement, Context, Hsla, MouseButton, MouseDownEvent, div, hsla, prelude::*};
use oni_i18n::tr;
use oni_params::mixer::{self, BANDS, Grip, Part, SWATCHES};
use oni_settings::spectrogram::Band;

/// A spoke's opacity while its band is not the one chosen.
const SPOKE_REST: f32 = 0.65;
/// A point's size at rest and lit, and the halo round a lit one.
const MARK: f32 = 6.0;
const LIT: f32 = 10.0;
const HALO: f32 = 18.0;
/// A tab's swatch.
const SWATCH: f32 = 10.0;

fn swatch(band: Band, opacity: f32) -> Hsla {
    Hsla { a: opacity, ..theme::raw(SWATCHES[band.index()]) }
}

/// A band's hue at `offset` degrees from its centre, as its hue slider's ends show it.
fn hue_at(band: Band, offset: f32) -> Hsla {
    hsla(((band.centre() + offset) / 360.0).rem_euclid(1.0), 1.0, 0.57, 0.55)
}

impl Studio {
    pub fn mixer_body(&self, cx: &Context<Self>) -> AnyElement {
        let s = self.settings();
        let marked = mixer::marked(s);
        let band = Band::ALL[self.editor.panel.plots.band.min(7)];
        let tabs = Band::ALL.into_iter().map(|b| {
            let i = b.index();
            let dot = div().absolute().top(px(theme::SPACE_XS)).right(px(theme::SPACE_XS)).size(px(theme::SPACE_XS)).rounded_full().bg(c(theme::ACCENT));
            let face = div().size(px(SWATCH)).rounded_full().bg(swatch(b, 1.0));
            let t = ds::segment(format!("mixer-{}", BANDS[i]), "", i == band.index()).flex_1().child(face).when(marked[i], |d| d.child(dot));
            t.told(tr(BANDS[i])).on_click(cx.listener(move |this, _e, _w, cx| {
                this.editor.panel.plots.band = i;
                cx.notify();
            }))
        });
        let sliders = (0..3).map(|field| self.band_slider(band, field, cx));
        div().flex().flex_col().gap(px(theme::SPACE_SM)).child(self.wheel(cx)).child(ds::segmented().children(tabs)).children(sliders).into_any_element()
    }

    /// The ring, its dashed rest, a spoke per band and its two points, the chosen band's spoke whole.
    fn wheel(&self, cx: &Context<Self>) -> impl IntoElement {
        let (w, sp) = (wheel(), &self.settings().spectrogram);
        let (centre, chosen) = (w.centre(), Band::ALL[self.editor.panel.plots.band.min(7)]);
        let mut strokes = vec![Stroke::new(plot::ring(centre, w.outer()), c(theme::TRACK), 1.0)];
        let rest = w.outer() * mixer::Wheel::fraction_of_saturation(0.0);
        strokes.push(Stroke { dash: Some(4.0), ..Stroke::new(plot::ring(centre, rest), Hsla { a: 0.5, ..c(theme::TRACK) }, 1.0) });
        let mut discs = Vec::new();
        for band in Band::ALL {
            let spoke = if band == chosen { 1.0 } else { SPOKE_REST };
            strokes.push(Stroke::new(vec![centre, w.tip(band, sp)], swatch(band, spoke), 1.0));
            for part in [Part::Tip, Part::Luma] {
                let grip = Grip { band, part };
                let (at, lit) = (w.position(grip, sp), self.editor.panel.plots.lit == Some(grip));
                if lit {
                    discs.push(Disc { at, size: HALO, fill: swatch(band, 0.25), edge: None });
                }
                let size = if lit { LIT } else { MARK };
                discs.push(match part {
                    Part::Tip => Disc { at, size, fill: swatch(band, 1.0), edge: None },
                    Part::Luma => Disc { at, size, fill: c(theme::CANVAS), edge: Some((swatch(band, 1.0), 1.0)) },
                });
            }
        }
        let plot = screen(SIDE, SIDE, false, [plot::overlay(strokes, discs).into_any_element()]).cursor_crosshair().child(geom::probe("plot:wheel"));
        plot.on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _w, cx| this.wheel_press(e, cx)))
    }

    /// A press takes the nearest point where it is, never jumping it; a double click rests that point's own axes.
    fn wheel_press(&mut self, e: &MouseDownEvent, cx: &mut Context<Self>) {
        let Some(at) = local("plot:wheel", e.position) else { return };
        let grab = mixer::grab(wheel(), at, self.settings());
        (self.editor.panel.plots.lit, self.editor.panel.plots.band) = (Some(grab.grip), grab.grip.band.index());
        if e.click_count >= 2 {
            let next = mixer::reset(grab.grip, self.settings());
            return self.editor_write(next, cx);
        }
        self.editor_hold(Held::Wheel(grab, at), cx);
    }

    /// One of the chosen band's sliders, its rest ticked at the middle, its ends inked as it moves the colour.
    fn band_slider(&self, band: Band, field: usize, cx: &Context<Self>) -> AnyElement {
        let s = self.settings();
        let id = TRACKS[field];
        let (low, high) = mixer::range(field, band);
        let ground = match field {
            0 => (hue_at(band, low), hue_at(band, high)),
            1 => (hsla(0.0, 0.0, 0.5, 0.55), swatch(band, 0.55)),
            _ => (hsla(0.0, 0.0, 0.0, 0.55), hsla(0.0, 0.0, 1.0, 0.55)),
        };
        let r = rail::Rail { at: mixer::place(s, band, field), rest: vec![(0.0 - low) / (high - low)], levels: Vec::new(), ground: Some(ground) };
        let near = oni_params::get("mixer.bands").is_some_and(|p| crate::ds::keycap::touch(&format!("block:{}", p.block), true).over);
        let look = rail::Look { near, ..rail::grounded(&r) };
        let track = rail::lit(id, r, look).on_mouse_down(MouseButton::Left, cx.listener(move |this, e: &MouseDownEvent, _w, cx| this.band_press(field, e, cx)));
        let key = |up: bool| {
            rail::nudge(id, up).on_click(cx.listener(move |this, _e, _w, cx| {
                let band = Band::ALL[this.editor.panel.plots.band.min(7)];
                let next = mixer::nudged(this.settings(), band, field, up);
                this.editor_write(next, cx);
            }))
        };
        let value = div().text_color(c(theme::TEXT_SECONDARY)).child(mixer::readout(field, mixer::value(s, band, field)));
        rail::row(id, tr(mixer::FIELDS[field]), value, key(false), track, key(true)).into_any_element()
    }

    /// A press on a band's slider takes the knob under the pointer; a double click lays its rest.
    fn band_press(&mut self, field: usize, e: &MouseDownEvent, cx: &mut Context<Self>) {
        let band = Band::ALL[self.editor.panel.plots.band.min(7)];
        if e.click_count >= 2 {
            let next = mixer::with_value(self.settings(), band, field, 0.0);
            return self.editor_write(next, cx);
        }
        self.editor_hold(Held::Band(field), cx);
        self.editor_drag(e.position, cx);
    }
}
