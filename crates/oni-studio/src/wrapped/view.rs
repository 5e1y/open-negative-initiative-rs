//! The year on film on black: a strip of frames pulled down through the gate, a scene a frame in the light of its own
//! photo, the window lit by the scene in the gate and the keys beside it; past the last scene, every card laid out.

use crate::ds::theme::{self, SELECTED, TEXT_SECONDARY, brand, c, px};
use crate::ds::{cap, motion};
use crate::studio::Studio;
use crate::wrapped::developing::Need;
use crate::wrapped::frame::{self, FRAME, INNER, Laid, PAD, PITCH, at, display, perforations};
use crate::wrapped::story::{HOLD, run_along};
use gpui::{AnyElement, ClickEvent, Context, Div, MouseButton, ObjectFit, Pixels, Size, div, img, prelude::*};
use oni_engine::year::{ACCOUNT, HASHTAG};
use oni_i18n::tr;

pub use crate::wrapped::frame::DISPLAY;

/// The neighbours' glimpse above and below the gate, and a frame beside the gate, dimmed.
const PEEK: f32 = 22.0;
const BESIDE: f32 = 0.4;
/// Where the story's segments lie under the gate's top, in units.
const SEGMENTS_TOP: f32 = 18.0;
/// The loading gate's year and line and the room between them, in units.
const YEAR: f32 = 80.0;
const DEVELOPING: f32 = 21.0;
const GAP: f32 = 14.0;
/// The cards laid out to share: room for the words above them and the keys under them, their heading, in points;
/// the film between two and the ring of the one under the pointer, in units.
const SHARE_WORDS: f32 = 150.0;
const SHARE_KEYS: f32 = 96.0;
const SHARE_HEADING: f32 = 34.0;
const SHARE_GAP: f32 = 28.0;
const RING: f32 = 6.0;

/// The frame's units in points and its corner in a window `room` large: the gate takes the window's height but for a
/// glimpse of its neighbours, centred, its keys beside it.
pub fn frame_laid(room: Size<Pixels>) -> (f32, (f32, f32)) {
    let (width, height) = (f32::from(room.width), f32::from(room.height));
    let u = ((height - 2.0 * PEEK) / FRAME.1).min((width - 2.0 * theme::SPACE_LG) / FRAME.0);
    (u, (((width - (FRAME.0 * u).round()) / 2.0).round(), ((height - (FRAME.1 * u).round()) / 2.0).round()))
}

impl Studio {
    /// The story over the whole window while it is shown, in the dark appearance's colours whatever the interface's:
    /// the film running unexposed while the year is read, the strip once read, every card once told.
    pub fn wrapped_view(&self, room: Size<Pixels>, cx: &Context<Self>) -> Option<AnyElement> {
        let w = self.wrapped.shown.then_some(&self.wrapped)?;
        Some(theme::on_black(|| {
            let stage = div().id("wrapped").absolute().inset_0().occlude().overflow_hidden().bg(c(brand::GROUND)).text_color(c(SELECTED));
            let laid = match () {
                _ if w.reading => self.developing(room, cx),
                _ if w.board => self.board(room, cx),
                _ => self.strip(room, cx),
            };
            stage.child(laid).into_any_element()
        }))
    }

    /// The gate while the year is read: the film runs through it unexposed, the year and one line on it.
    fn developing(&self, room: Size<Pixels>, cx: &Context<Self>) -> Div {
        let (u, (x, y)) = frame_laid(room);
        let still = motion::reduced();
        let along = run_along(motion::since_start(), still);
        let year = display(YEAR, u).whitespace_nowrap().child(self.wrapped.year.to_string());
        let words = div().absolute().left(at(PAD, u)).w(at(INNER, u)).top_0().bottom_0().flex().flex_col().justify_center().gap(at(GAP, u));
        let words = words.child(year).child(display(DEVELOPING, u).child(tr("Developing your year").to_string()));
        let gate = div().absolute().left(px(x)).top(px(y)).w(at(FRAME.0, u)).h(at(FRAME.1, u)).overflow_hidden().bg(c(brand::GROUND));
        let gate = gate.child(perforations(u, along, false)).child(perforations(u, along, true)).child(words);
        let close = cap("wrapped-close", Some("cross"), tr("Close"), theme::KEYCAP, true).on_click(cx.listener(|this, _e, _w, cx| this.close_wrapped(cx)));
        let keys = beside(room, u).child(close);
        div().absolute().inset_0().child(gate).child(keys).children((!still && !self.wrapped.frozen()).then(motion::next_frame))
    }

    /// The strip: the scene in the gate and a glimpse of its neighbours in the light of its own photo, the story's
    /// segments over it and its keys beside it; a click left of the gate winds back, anywhere else pulls the next.
    fn strip(&self, room: Size<Pixels>, cx: &Context<Self>) -> Div {
        let w = &self.wrapped;
        let now = w.now();
        if w.sharing.is_some() {
            // The card alone at its own size, its window's worth where the window's picture is taken.
            let card = w.card.map(|k| div().absolute().left(px(k.at.0)).top(px(k.at.1)).child(frame::frame(&self.laid(k.scene, k.u, now), cx)));
            return div().absolute().inset_0().children(card);
        }
        let (u, (x, y)) = frame_laid(room);
        let gate = (FRAME.0 * u).round();
        let touch = div().id("wrapped-touch").absolute().inset_0();
        let touch = touch.on_mouse_down(MouseButton::Left, cx.listener(|this, _e, _w, cx| this.wrapped_press(true, cx)));
        let touch = touch.on_mouse_up_out(MouseButton::Left, cx.listener(|this, _e, _w, cx| this.wrapped_press(false, cx)));
        let touch = touch.on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
            this.wrapped_press(false, cx);
            let back = f32::from(e.position().x) < (f32::from(window.viewport_size().width) - gate) / 2.0;
            this.wrapped_step(if back { -1 } else { 1 }, cx);
        }));
        let mut view = div().absolute().inset_0().opacity(w.entered(now)).child(touch);
        // The window around the strip stands in the light of the scene in the gate.
        for (i, light) in w.lights.iter().enumerate() {
            let lit = w.ambient(i, now);
            let backdrop = light.backdrop.clone().filter(|_| lit > 0.0);
            view = view.children(backdrop.map(|b| img(b).absolute().inset_0().size_full().object_fit(ObjectFit::Cover).opacity(lit)));
        }
        let s = w.strip(now);
        for i in w.at.saturating_sub(1)..(w.at + 2).min(w.scenes.len()) {
            let away = (i as f32 - s).abs().min(1.0);
            let top = (y + (i as f32 - s) * PITCH * u).round();
            let laid = self.laid(i, u, now);
            let shown = div().absolute().left(px(x)).top(px(top)).opacity(1.0 - (1.0 - BESIDE) * away).child(frame::frame(&laid, cx));
            view = view.child(shown.child(crate::ds::geom::probe(format!("wrapped-frame-{i}"))));
        }
        let held = w.held(now).as_secs_f32() / HOLD.as_secs_f32();
        let width = (INNER * u).round();
        let left = ((f32::from(room.width) - width) / 2.0).round();
        view = view.child(segments(w.scenes.len(), w.at, held).absolute().left(px(left)).top(px((y + SEGMENTS_TOP * u).round())).w(px(width)));
        view = view.child(beside(room, u).child(self.story_keys(cx)));
        let free = ((f32::from(room.width) - gate) / 2.0 - 2.0 * theme::SPACE_LG).round().max(0.0);
        let said = w.said.clone().map(|s| {
            let note = div().absolute().left(px(theme::SPACE_LG)).bottom(px(theme::SPACE_LG)).w(px(free)).text_size(px(theme::LABEL_SIZE));
            note.line_height(px(theme::NOTE_LINE)).text_color(c(TEXT_SECONDARY)).child(s)
        });
        view.children(said).children((!w.frozen() && w.moving(now)).then(motion::next_frame))
    }

    /// Scene `i` as its frame shows it at `now`; told whole, still and exposed while its card is taken.
    fn laid(&self, i: usize, u: f32, now: std::time::Instant) -> Laid<'_> {
        let w = &self.wrapped;
        let scene = &w.scenes[i];
        // A photo filling its card waits to be developed that large, its thumbnail laid only where it could not be.
        let card = Need::of(scene.kind) == Need::Card;
        let thumb = |j: usize, p: &String| (!card || !w.owed.contains(&(i, j))).then(|| w.pictures.get(p).or_else(|| self.gallery.tiles.get(p))).flatten();
        let photos: Vec<_> = scene.photos.iter().enumerate().map(|(j, p)| w.developed.get(&(i, j)).or_else(|| thumb(j, p)).cloned()).collect();
        let exposed = photos.first().is_some_and(Option::is_some);
        let light = w.lights.get(i).cloned().unwrap_or_default();
        if w.sharing.is_some() || w.board {
            return Laid { scene, u, told: 1.0, drift: 0.0, number: i + 1, photos, light, exposure: 1.0 };
        }
        let drift = if i == w.at { (w.held(now).as_secs_f32() / HOLD.as_secs_f32()).min(1.0) } else { 0.0 };
        Laid { scene, u, told: w.told(i, now), drift, number: i + 1, photos, light, exposure: w.exposure(i, exposed, now) }
    }

    /// What saves the cards, then the film's own keys, then the way out; they take their clicks from the strip's.
    fn story_keys(&self, cx: &Context<Self>) -> Div {
        let w = &self.wrapped;
        let (pause, word) = if w.paused { ("play", tr("Play")) } else { ("pause", tr("Pause")) };
        let keys = div().occlude().flex().flex_col().gap(px(theme::SPACE_SM));
        keys.child(cap("save-all", Some("download"), tr("Save All"), theme::ACCENT, true).on_click(cx.listener(|this, _e, window, cx| this.save_wrapped(true, window, cx))))
            .child(cap("save-card", Some("download"), tr("Save Card"), theme::KEYCAP, true).on_click(cx.listener(|this, _e, window, cx| this.save_wrapped(false, window, cx))))
            .child(cap("copy-card", Some("copy"), tr("Copy Card"), theme::KEYCAP, true).on_click(cx.listener(|this, _e, window, cx| this.copy_wrapped(window, cx))))
            .child(div().h(px(theme::SPACE_MD)))
            .child(cap("wrapped-previous", Some("arrow-up"), tr("Previous"), theme::KEYCAP, w.at > 0).on_click(cx.listener(|this, _e, _w, cx| this.wrapped_step(-1, cx))))
            .child(cap("wrapped-pause", Some(pause), word, theme::KEYCAP, true).on_click(cx.listener(|this, _e, _w, cx| this.wrapped_pause(cx))))
            .child(cap("wrapped-next", Some("arrow-down"), tr("Next"), theme::KEYCAP, true).on_click(cx.listener(|this, _e, _w, cx| this.wrapped_step(1, cx))))
            .child(div().h(px(theme::SPACE_MD)))
            .child(cap("wrapped-close", Some("cross"), tr("Close"), theme::KEYCAP, true).on_click(cx.listener(|this, _e, _w, cx| this.close_wrapped(cx))))
    }

    /// Every card at once, as large as the window holds them in at most three rows, ringed under the pointer; a click
    /// on one saves it alone.
    fn board(&self, room: Size<Pixels>, cx: &Context<Self>) -> Div {
        let w = &self.wrapped;
        let (width, height) = (f32::from(room.width), f32::from(room.height));
        let n = w.scenes.len();
        let rows = if n > 12 { 3 } else if n > 5 { 2 } else { 1 };
        let columns = n.div_ceil(rows);
        let across = (width - 2.0 * theme::SPACE_LG) / (columns as f32 * (FRAME.0 + SHARE_GAP));
        let down = (height - SHARE_WORDS - SHARE_KEYS) / (rows as f32 * (FRAME.1 + SHARE_GAP));
        let u = across.min(down);
        let (step_x, step_y) = ((FRAME.0 + SHARE_GAP) * u, (FRAME.1 + SHARE_GAP) * u);
        let now = w.now();
        let card = |i: usize| {
            let (x, y) = ((width - columns as f32 * step_x + SHARE_GAP * u) / 2.0 + (i % columns) as f32 * step_x, SHARE_WORDS + (i / columns) as f32 * step_y);
            let ring = div().id(("wrapped-card", i)).absolute().inset_0().cursor_pointer().border(px((RING * u).max(2.0).round()));
            let ring = ring.border_color(gpui::transparent_black());
            let ring = ring.hover(|s| s.border_color(c(SELECTED))).child(crate::ds::geom::probe(format!("wrapped-card-{i}")));
            let ring = ring.role(gpui::Role::Button).aria_label(oni_i18n::tr!("Save card {number}", number = i + 1));
            let ring = ring.on_click(cx.listener(move |this, _e, window, cx| this.save_card(i, window, cx)));
            div().absolute().left(px(x.round())).top(px(y.round())).child(frame::frame(&self.laid(i, u, now), cx)).child(ring)
        };
        let heading = display(SHARE_HEADING, 1.0).text_color(c(SELECTED)).child(tr("Your year, ready to share"));
        let sentence = tr("Post the cards in your story and tag {} with {}. A click on a card saves it alone.").replacen("{}", ACCOUNT, 1).replacen("{}", HASHTAG, 1);
        let note = div().text_size(px(theme::LABEL_SIZE)).line_height(px(theme::NOTE_LINE)).text_color(c(TEXT_SECONDARY)).text_center().child(sentence);
        let words = div().absolute().left_0().right_0().top(px(theme::SPACE_LG)).h(px(SHARE_WORDS - theme::SPACE_LG)).flex().flex_col().items_center();
        let words = words.justify_center().gap(px(theme::SPACE_SM)).child(heading).child(note);
        let said = div().w_full().text_size(px(theme::CAPTION_SIZE)).text_color(c(TEXT_SECONDARY)).text_center().children(w.said.clone());
        let keys = div().flex().justify_center().gap(px(theme::SPACE_SM)).when(w.sharing.is_none(), |k| {
            k.child(cap("save-all", Some("download"), tr("Save All"), theme::ACCENT, true).on_click(cx.listener(|this, _e, window, cx| this.save_wrapped(true, window, cx))))
                .child(cap("wrapped-back", Some("arrow-up"), tr("Back"), theme::KEYCAP, true).on_click(cx.listener(|this, _e, _w, cx| this.wrapped_step(-1, cx))))
                .child(cap("wrapped-close", Some("cross"), tr("Close"), theme::KEYCAP, true).on_click(cx.listener(|this, _e, _w, cx| this.close_wrapped(cx))))
        });
        let foot = div().absolute().left_0().right_0().top(px(height - SHARE_KEYS + theme::SPACE_XS)).flex().flex_col().gap(px(theme::SPACE_MD));
        div().absolute().inset_0().child(words).children((0..n).map(card)).child(foot.child(said).child(keys))
    }
}

/// The column beside the gate the keys stand in, centred on its height.
fn beside(room: Size<Pixels>, u: f32) -> Div {
    let left = ((f32::from(room.width) + (FRAME.0 * u).round()) / 2.0 + theme::SPACE_LG).round();
    div().absolute().left(px(left)).top_0().bottom_0().flex().flex_col().justify_center()
}

/// The story's place: a segment a scene, those told lit, the one in the gate filling as it holds.
fn segments(count: usize, at: usize, held: f32) -> Div {
    let segment = |i: usize| {
        let lit = if i < at { 1.0 } else if i == at { held.clamp(0.0, 1.0) } else { 0.0 };
        let fill = div().h_full().w(gpui::relative(lit)).rounded_full().bg(c(SELECTED));
        div().flex_1().h(px(theme::PROGRESS_HEIGHT)).rounded_full().overflow_hidden().bg(c(brand::SEGMENT)).child(fill)
    };
    div().flex().gap(px(theme::SPACE_XS)).children((0..count).map(segment))
}
