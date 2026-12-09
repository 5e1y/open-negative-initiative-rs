//! The year's scenes, one at a time on a 9 by 16 frame on black, laid as the app lays them: a photo filling the frame
//! under its words, a print, a wall, the year's colours or its summary; a click or an arrow goes on, Escape closes.

use crate::studio::Studio;
use gpui::{AnyElement, Context, FontWeight, ObjectFit, Pixels, Size, div, img, linear_color_stop, linear_gradient, prelude::*, px, rgb, rgba};
use crate::wrapped::{HOLD, TELL};
use oni_app::wrapped::{Kind, Scene, figure};
use oni_i18n::tr;

/// A frame's units, 360 by 640, a phone's story; a story's players cover what lies above `SAFE_TOP` and under
/// `SAFE_BOTTOM`.
const FRAME: (f32, f32) = (360.0, 640.0);
const SAFE_TOP: f32 = 100.0;
const SAFE_BOTTOM: f32 = 512.0;
const PAD: f32 = 24.0;
/// The display face, for every figure, headline and label; the edge of a print.
const DISPLAY: &str = "Zalando Sans Expanded";
const PAPER: u32 = 0xf4f1ea;

impl Studio {
    /// The story over the whole window while it is shown, the year's reading said until it is read.
    pub fn wrapped_view(&self, room: Size<Pixels>, cx: &Context<Self>) -> Option<AnyElement> {
        let w = self.wrapped.shown.then_some(&self.wrapped)?;
        let u = (f32::from(room.height) - 48.0).min(f32::from(room.width) * FRAME.1 / FRAME.0) / FRAME.1;
        let frame = div().relative().w(px(FRAME.0 * u)).h(px(FRAME.1 * u)).overflow_hidden().bg(rgb(0x000000)).text_color(rgb(0xffffff));
        let frame = match w.scenes.get(w.at) {
            Some(scene) => frame.child(self.scene(scene, u)).child(progress(w.scenes.len(), w.at, w.shown_for().as_secs_f32() / HOLD.as_secs_f32(), u)),
            None => frame.flex().items_center().justify_center().child(div().text_size(px(15.0 * u)).child(tr("Developing your year").to_string())),
        };
        let frame = frame.id("wrapped-frame").on_click(cx.listener(|this, e: &gpui::ClickEvent, window, cx| {
            let ahead = f32::from(e.position().x) > f32::from(window.viewport_size().width) / 2.0;
            this.wrapped_step(if ahead { 1 } else { -1 }, cx);
        }));
        let close = div().id("wrapped-close").absolute().top(px(16.0)).right(px(20.0)).text_size(px(22.0)).cursor_pointer().text_color(rgb(0xffffff)).child("×");
        let close = close.on_click(cx.listener(|this, _e, _w, cx| this.close_wrapped(cx)));
        let veil = div().id("wrapped").absolute().inset_0().occlude().bg(rgb(0x000000)).flex().items_center().justify_center();
        Some(veil.child(frame).child(close).into_any_element())
    }

    /// One scene: its pictures laid by its kind, its words over or under them.
    fn scene(&self, s: &Scene, u: f32) -> AnyElement {
        let (pictures, tiles) = (&self.wrapped.pictures, &self.tiles);
        let photo = |i: usize| s.photos.get(i).and_then(|p| pictures.get(p).or_else(|| tiles.get(p))).cloned();
        let full = matches!(s.kind, Kind::Title | Kind::Hero);
        let mut scene = div().absolute().inset_0();
        if full && let Some(p) = photo(0) {
            scene = scene.child(img(p).absolute().inset_0().size_full().object_fit(ObjectFit::Cover));
            let fade = linear_gradient(180.0, linear_color_stop(rgba(0x00000000), 0.25), linear_color_stop(rgba(0x000000e6), 0.85));
            scene = scene.child(div().absolute().inset_0().bg(fade));
        }
        let room = div().absolute().left(px(PAD * u)).right(px(PAD * u)).top(px(SAFE_TOP * u)).h(px((SAFE_BOTTOM - SAFE_TOP) * u)).flex().flex_col().gap(px(14.0 * u));
        let laid: Option<AnyElement> = match s.kind {
            Kind::Print => photo(0).map(|p| {
                let print = div().p(px(10.0 * u)).bg(rgb(PAPER)).child(img(p).w_full().h(px(200.0 * u)).object_fit(ObjectFit::Contain));
                print.into_any_element()
            }),
            Kind::Mosaic => {
                let tile = |i: usize| photo(i).map(|p| img(p).w(px(100.0 * u)).h(px(100.0 * u)).object_fit(ObjectFit::Cover));
                Some(div().flex().flex_wrap().gap(px(4.0 * u)).children((0..s.photos.len().min(9)).filter_map(tile)).into_any_element())
            }
            Kind::Palette => {
                let slice = |&([r, g, b], share): &([u8; 3], f32)| {
                    let colour = (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b);
                    div().h_full().flex_basis(px(0.0)).flex_grow(share.max(0.02)).bg(rgb(colour))
                };
                Some(div().flex().h(px(180.0 * u)).w_full().children(s.swatches.iter().map(slice)).into_any_element())
            }
            Kind::Summary => photo(0).map(|p| img(p).w_full().h(px(150.0 * u)).object_fit(ObjectFit::Cover).into_any_element()),
            _ => None,
        };
        let told = (self.wrapped.shown_for().as_secs_f32() / TELL.as_secs_f32()).min(1.0);
        let words = words(s, told, u);
        let room = match laid {
            Some(laid) => room.child(laid).child(words),
            None => room.justify_end().child(words),
        };
        scene.child(room).into_any_element()
    }
}

/// The scene's words: the eyebrow, the figure counted up as the scene tells itself or worded, the headline, the note
/// and the summary's lines.
fn words(s: &Scene, told: f32, u: f32) -> gpui::Div {
    let display = |size: f32| div().font_family(DISPLAY).font_weight(FontWeight::BLACK).text_size(px(size * u)).line_height(px(size * u * 0.95));
    let figure_text = match s.count {
        Some(n) => format!("{}{}", figure((n as f32 * (1.0 - (1.0 - told).powi(3))).round() as usize), s.unit),
        None => s.figure.clone(),
    };
    let mut block = div().flex().flex_col().gap(px(6.0 * u));
    if !s.eyebrow.is_empty() {
        block = block.child(display(12.0).text_color(rgba(0xffffffd9)).child(s.eyebrow.to_uppercase()));
    }
    if !figure_text.is_empty() {
        block = block.child(display(if s.size > 0.0 { s.size } else { 64.0 }).child(figure_text));
    }
    if !s.headline.is_empty() {
        block = block.child(display(20.0).child(s.headline.clone()));
    }
    if !s.note.is_empty() {
        block = block.child(div().text_size(px(14.0 * u)).font_weight(FontWeight::MEDIUM).text_color(rgba(0xfffffff2)).child(s.note.clone()));
    }
    let line = |l: &oni_app::wrapped::Line| {
        let label = div().flex_1().text_color(rgba(0xffffffb3)).child(l.label.to_uppercase());
        div().flex().text_size(px(12.0 * u)).font_family(DISPLAY).font_weight(FontWeight::BLACK).child(label).child(l.value.to_uppercase())
    };
    block.children(s.lines.iter().map(line))
}

/// The story's place: a segment a scene, those told lit, the one shown filling as it holds.
fn progress(count: usize, at: usize, held: f32, u: f32) -> gpui::Div {
    let segment = |i: usize| {
        let lit = if i < at { 1.0 } else if i == at { held.clamp(0.0, 1.0) } else { 0.0 };
        let fill = div().h_full().w(gpui::relative(lit)).bg(rgba(0xffffffee));
        div().flex_1().h(px(2.5 * u)).rounded(px(2.0 * u)).overflow_hidden().bg(rgba(0xffffff4d)).child(fill)
    };
    div().absolute().top(px(12.0 * u)).left(px(12.0 * u)).right(px(12.0 * u)).flex().gap(px(3.0 * u)).children((0..count).map(segment))
}
