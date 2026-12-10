//! The year's scenes, one at a time on a 9 by 16 frame on black, laid as the app lays them: a photo filling the frame
//! under its words, a print, a wall, the year's colours or its summary; a click or an arrow goes on, Escape closes.

use crate::studio::Studio;
use gpui::{AnyElement, Context, FontWeight, ObjectFit, Pixels, Size, div, img, linear_color_stop, linear_gradient, prelude::*, rgb, rgba};
use crate::ds::cap;
use crate::theme::{self, px};
use crate::wrapped::{HOLD, TELL};
use oni_engine::wrapped::{Kind, Scene, figure};
use oni_engine::year::{ACCOUNT, HASHTAG};
use oni_i18n::tr;

/// The frame's units in points and its corner in the window `room` large: the frame centred, its keys beside it.
pub fn frame_laid(room: Size<Pixels>) -> (f32, (f32, f32)) {
    let (width, height) = (f32::from(room.width), f32::from(room.height));
    let u = ((height - 2.0 * theme::SPACE_LG) / FRAME.1).min((width - 2.0 * (COLUMN + theme::SPACE_LG)) / FRAME.0);
    (u, ((width - (FRAME.0 * u).round()) / 2.0, (height - (FRAME.1 * u).round()) / 2.0))
}

/// A frame's units, 360 by 640, a phone's story; a story's players cover what lies above `SAFE_TOP` and under
/// `SAFE_BOTTOM`.
pub const FRAME: (f32, f32) = (360.0, 640.0);
/// The keys' column beside the frame, a column as wide left of it keeping the frame centred.
const COLUMN: f32 = 120.0;
const SAFE_TOP: f32 = 100.0;
const SAFE_BOTTOM: f32 = 512.0;
const PAD: f32 = 24.0;
/// The cards laid out to share: the words above them, the keys under them, and the film between two, in units.
const SHARE_WORDS: f32 = 120.0;
const SHARE_KEYS: f32 = 120.0;
const SHARE_GAP: f32 = 16.0;
/// The display face, for every figure, headline and label; the edge of a print.
pub const DISPLAY: &str = "Zalando Sans Expanded";
const PAPER: u32 = 0xf4f1ea;

impl Studio {
    /// The story over the whole window while it is shown, the year's reading said until it is read, every card laid
    /// out once it is told.
    pub fn wrapped_view(&self, room: Size<Pixels>, cx: &Context<Self>) -> Option<AnyElement> {
        let w = self.wrapped.shown.then_some(&self.wrapped)?;
        let veil = div().id("wrapped").absolute().inset_0().occlude().bg(rgb(0x000000)).text_color(rgb(0xffffff));
        if w.board {
            return Some(veil.child(self.board(room, cx)).into_any_element());
        }
        let (u, _) = frame_laid(room);
        let frame = div().relative().w(px((FRAME.0 * u).round())).h(px((FRAME.1 * u).round())).overflow_hidden().bg(rgb(0x000000));
        let told = if w.sharing { 1.0 } else { (w.shown_for().as_secs_f32() / TELL.as_secs_f32()).min(1.0) };
        let frame = match w.scenes.get(w.at) {
            Some(scene) if w.sharing => frame.child(self.scene(scene, u, told)).child(band(u)),
            Some(scene) => frame.child(self.scene(scene, u, told)).child(progress(w.scenes.len(), w.at, w.shown_for().as_secs_f32() / HOLD.as_secs_f32(), u)),
            None => frame.flex().items_center().justify_center().child(div().text_size(px((15.0 * u).round())).child(tr("Developing your year").to_string())),
        };
        let frame = frame.id("wrapped-frame").on_click(cx.listener(|this, e: &gpui::ClickEvent, window, cx| {
            let ahead = f32::from(e.position().x) > f32::from(window.viewport_size().width) / 2.0;
            this.wrapped_step(if ahead { 1 } else { -1 }, cx);
        }));
        let told_all = !w.scenes.is_empty();
        let keys = div().w(px(COLUMN)).flex().flex_col().gap(px(theme::SPACE_SM)).when(!w.sharing, |k| {
            k.when(told_all, |k| {
                let paused = w.paused();
                let (pause, word) = if paused { ("play", tr("Play")) } else { ("pause", tr("Pause")) };
                k.child(cap("save-all", Some("download"), tr("Save All"), theme::ACCENT, true).on_click(cx.listener(|this, _e, window, cx| this.save_wrapped(true, window, cx))))
                    .child(cap("save-card", Some("download"), tr("Save Card"), theme::KEYCAP, true).on_click(cx.listener(|this, _e, window, cx| this.save_wrapped(false, window, cx))))
                    .child(cap("copy-card", Some("copy"), tr("Copy Card"), theme::KEYCAP, true).on_click(cx.listener(|this, _e, window, cx| this.copy_wrapped(window, cx))))
                    .child(div().h(px(theme::SPACE_MD)))
                    .child(cap("wrapped-previous", Some("arrow-up"), tr("Previous"), theme::KEYCAP, w.at > 0).on_click(cx.listener(|this, _e, _w, cx| this.wrapped_step(-1, cx))))
                    .child(cap("wrapped-pause", Some(pause), word, theme::KEYCAP, true).on_click(cx.listener(|this, _e, _w, cx| this.wrapped_pause(cx))))
                    .child(cap("wrapped-next", Some("arrow-down"), tr("Next"), theme::KEYCAP, true).on_click(cx.listener(|this, _e, _w, cx| this.wrapped_step(1, cx))))
                    .child(div().h(px(theme::SPACE_MD)))
            })
            .child(cap("wrapped-close", Some("cross"), tr("Close"), theme::KEYCAP, true).on_click(cx.listener(|this, _e, _w, cx| this.close_wrapped(cx))))
        });
        let row = div().absolute().inset_0().flex().items_center().justify_center().gap(px(theme::SPACE_LG)).child(div().w(px(COLUMN))).child(frame).child(keys);
        let said = w.said.clone().map(|s| div().absolute().left(px(theme::SPACE_LG)).bottom(px(theme::SPACE_LG)).text_size(px(theme::BODY_SIZE)).text_color(rgba(0xffffffb3)).child(s));
        Some(veil.child(row).children(said).into_any_element())
    }

    /// Every card at once, as large as the window holds them in at most three rows; a click on one saves it alone.
    fn board(&self, room: Size<Pixels>, cx: &Context<Self>) -> gpui::Div {
        let w = &self.wrapped;
        let n = w.scenes.len();
        let rows = if n > 12 { 3 } else if n > 5 { 2 } else { 1 };
        let columns = n.div_ceil(rows);
        let across = (f32::from(room.width) - 2.0 * theme::SPACE_LG) / (columns as f32 * (FRAME.0 + SHARE_GAP));
        let down = (f32::from(room.height) - SHARE_WORDS - SHARE_KEYS) / (rows as f32 * (FRAME.1 + SHARE_GAP));
        let u = across.min(down);
        let card = |i: usize| {
            let frame = div().id(("wrapped-card", i)).relative().w(px((FRAME.0 * u).round())).h(px((FRAME.1 * u).round())).overflow_hidden().cursor_pointer();
            let frame = frame.child(self.scene(&w.scenes[i], u, 1.0)).child(band(u)).child(crate::geom::probe(format!("wrapped-card-{i}")));
            frame.on_click(cx.listener(move |this, _e, window, cx| this.save_card(i, window, cx)))
        };
        let gap = px((SHARE_GAP * u).round());
        let row = |r: usize| div().flex().gap(gap).children((r * columns..n.min((r + 1) * columns)).map(card));
        let heading = div().font_family(DISPLAY).font_weight(FontWeight::BLACK).text_size(px(theme::HEADING_SIZE)).child(tr("Your year, ready to share"));
        let sentence = tr("Post the cards in your story and tag {} with {}. A click on a card saves it alone.").replacen("{}", ACCOUNT, 1).replacen("{}", HASHTAG, 1);
        let words = div().h(px(SHARE_WORDS)).flex().flex_col().items_center().justify_center().gap(px(theme::SPACE_SM)).child(heading);
        let words = words.child(div().text_size(px(theme::BODY_SIZE)).text_color(rgba(0xffffffb3)).child(sentence));
        let keys = div().flex().gap(px(theme::SPACE_SM)).when(!w.sharing, |k| {
            k.child(cap("save-all", Some("download"), tr("Save All"), theme::ACCENT, true).on_click(cx.listener(|this, _e, window, cx| this.save_wrapped(true, window, cx))))
                .child(cap("wrapped-back", Some("arrow-up"), tr("Back"), theme::KEYCAP, true).on_click(cx.listener(|this, _e, _w, cx| this.wrapped_step(-1, cx))))
                .child(cap("wrapped-close", Some("cross"), tr("Close"), theme::KEYCAP, true).on_click(cx.listener(|this, _e, _w, cx| this.close_wrapped(cx))))
        });
        let said = div().text_size(px(theme::CAPTION_SIZE)).text_color(rgba(0xffffffb3)).children(w.said.clone());
        let foot = div().h(px(SHARE_KEYS)).flex().flex_col().items_center().justify_center().gap(px(theme::SPACE_SM)).child(said).child(keys);
        let cards = div().flex_1().flex().flex_col().items_center().justify_center().gap(gap).children((0..rows).map(row));
        div().absolute().inset_0().flex().flex_col().child(words).child(cards).child(foot)
    }

    /// One scene: its pictures laid by its kind, its words over or under them, `told` of the way through telling.
    fn scene(&self, s: &Scene, u: f32, told: f32) -> AnyElement {
        let (pictures, tiles) = (&self.wrapped.pictures, &self.tiles);
        let photo = |i: usize| s.photos.get(i).and_then(|p| pictures.get(p).or_else(|| tiles.get(p))).cloned();
        let full = matches!(s.kind, Kind::Title | Kind::Hero);
        let mut scene = div().absolute().inset_0();
        if full && let Some(p) = photo(0) {
            scene = scene.child(img(p).absolute().inset_0().size_full().object_fit(ObjectFit::Cover));
            let fade = linear_gradient(180.0, linear_color_stop(rgba(0x00000000), 0.25), linear_color_stop(rgba(0x000000e6), 0.85));
            scene = scene.child(div().absolute().inset_0().bg(fade));
        }
        let room = div().absolute().left(px((PAD * u).round())).right(px((PAD * u).round())).top(px((SAFE_TOP * u).round()))
            .h(px(((SAFE_BOTTOM - SAFE_TOP) * u).round())).flex().flex_col().gap(px((14.0 * u).round()));
        let laid: Option<AnyElement> = match s.kind {
            Kind::Print => photo(0).map(|p| {
                let print = div().p(px((10.0 * u).round())).bg(rgb(PAPER)).child(img(p).w_full().h(px((200.0 * u).round())).object_fit(ObjectFit::Contain));
                print.into_any_element()
            }),
            Kind::Mosaic => {
                let tile = |i: usize| photo(i).map(|p| img(p).w(px((100.0 * u).round())).h(px((100.0 * u).round())).object_fit(ObjectFit::Cover));
                Some(div().flex().flex_wrap().gap(px((4.0 * u).round())).children((0..s.photos.len().min(9)).filter_map(tile)).into_any_element())
            }
            Kind::Palette => {
                let slice = |&([r, g, b], share): &([u8; 3], f32)| {
                    let colour = (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b);
                    div().h_full().flex_basis(px(0.0)).flex_grow(share.max(0.02)).bg(rgb(colour))
                };
                Some(div().flex().h(px((180.0 * u).round())).w_full().children(s.swatches.iter().map(slice)).into_any_element())
            }
            Kind::Summary => photo(0).map(|p| img(p).w_full().h(px((150.0 * u).round())).object_fit(ObjectFit::Cover).into_any_element()),
            _ => None,
        };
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
    let display = |size: f32| div().font_family(DISPLAY).font_weight(FontWeight::BLACK).text_size(px((size * u).round())).line_height(px((size * u * 0.95).round()));
    let figure_text = match s.count {
        Some(n) => format!("{}{}", figure((n as f32 * (1.0 - (1.0 - told).powi(3))).round() as usize), s.unit),
        None => s.figure.clone(),
    };
    let mut block = div().flex().flex_col().gap(px((6.0 * u).round()));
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
        block = block.child(div().text_size(px((14.0 * u).round())).font_weight(FontWeight::MEDIUM).text_color(rgba(0xfffffff2)).child(s.note.clone()));
    }
    let line = |l: &oni_engine::wrapped::Line| {
        let label = div().flex_1().text_color(rgba(0xffffffb3)).child(l.label.to_uppercase());
        div().flex().text_size(px((12.0 * u).round())).font_family(DISPLAY).font_weight(FontWeight::BLACK).child(label).child(l.value.to_uppercase())
    };
    block.children(s.lines.iter().map(line))
}

/// The brand's band a card carries at its foot, where a story's player leaves room.
fn band(u: f32) -> gpui::Div {
    let tag = |t: &'static str| div().font_family(DISPLAY).font_weight(FontWeight::BLACK).text_size(px((11.0 * u).round())).child(t);
    let band = div().absolute().left(px((PAD * u).round())).right(px((PAD * u).round())).bottom(px((28.0 * u).round())).flex().justify_between();
    band.text_color(rgba(0xffffffd9)).child(tag(HASHTAG)).child(tag(ACCOUNT))
}

/// The story's place: a segment a scene, those told lit, the one shown filling as it holds.
fn progress(count: usize, at: usize, held: f32, u: f32) -> gpui::Div {
    let segment = |i: usize| {
        let lit = if i < at { 1.0 } else if i == at { held.clamp(0.0, 1.0) } else { 0.0 };
        let fill = div().h_full().w(gpui::relative(lit)).bg(rgba(0xffffffee));
        div().flex_1().h(px((2.5 * u).round())).rounded(px((2.0 * u).round())).overflow_hidden().bg(rgba(0xffffff4d)).child(fill)
    };
    div().absolute().top(px((12.0 * u).round())).left(px((12.0 * u).round())).right(px((12.0 * u).round())).flex().gap(px((3.0 * u).round())).children((0..count).map(segment))
}
