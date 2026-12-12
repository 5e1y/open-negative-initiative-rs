//! The welcome over the whole window: the stage's picture, the screens one under the other,
//! each gift's words right of its film, the message last, the rail, the keys' band and the overture over them all.

use crate::ds::cap;
use crate::studio::Studio;
use crate::ds::theme::{self, CANVAS, FAMILY, SELECTED, TEXT_SECONDARY, brand, c, radius_card};
use crate::welcome::OVERTURE_END;
use crate::wrapped::view::DISPLAY;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ObjectFit, ParentElement, Pixels, Role, ScrollEvent,
    SharedString, Size, StatefulInteractiveElement, Styled, StyledImage, div, img, linear_color_stop, linear_gradient,
    prelude::FluentBuilder,
};
use crate::ds::theme::px;
use oni_engine::welcome::screens::{MESSAGE, gift_of, slot};
use oni_engine::welcome::{CONTEST, DONATE, INSTAGRAM, KIT_GIFT, MADE_WITH};
use oni_engine::stage::{direction, glide, unwrap};
use oni_i18n::tr;

/// The keys' band at the foot, the words' room kept clear of it above and below; `StageStyle` and `WelcomeStyle`.
const FOOT: f32 = 72.0;
const EDGE: f32 = 48.0;
const GAP: f32 = 56.0;
const RISE: f32 = 18.0;
const WORDS_WIDTH: f32 = 440.0;
const WORDS_SHARE: f32 = 0.38;
const HEADLINE: f32 = 34.0;
const HEADLINE_MEASURE: f32 = 13.0;
const LETTER_WIDTH: f32 = 620.0;
const FILM_MOST: f32 = 800.0;
const WINDOW_SHAPE: f32 = 0.625;
const FOOT_ABOVE: f32 = 0.07;
const FOOT_INTO: f32 = 0.02;
const FOOT_DARK: f32 = 0.92;
/// The rail's marks: their width, the page's mark and the others' heights.
const RAIL: (f32, f32, f32) = (3.0, 18.0, 8.0);
/// The overture's 1.6 ground and face, a scene's constants, and its beats in seconds (`OvertureStyle`).
const GROUND_1_6: u32 = 0x282828;
const OLD_FACE: &str = "ONI 1.6 Mark";
const MARK: f32 = 96.0;
const TURNING: f32 = 0.9;
const TURN: f32 = 0.7;
const LEAVING: f32 = 2.0;

/// Why ONI is free and why to tell others, the message's lead.
fn why_free() -> String {
    tr("Most tools for negatives are paid and keep to themselves a know-how digital nearly made us lose. Tell your friends about ONI before they spend hundreds on presets or software.").to_string()
}

fn settle(p: f32) -> f32 {
    1.0 - (1.0 - p.clamp(0.0, 1.0)).powi(4)
}

fn beat(t: f32, from: f32, length: f32) -> f32 {
    ((t - from) / length).clamp(0.0, 1.0)
}

/// A line of the stage's words: the body, a lead, or a hook.
fn says(text: impl Into<gpui::SharedString>, size: f32, hook: bool) -> gpui::Div {
    let ink = if hook { SELECTED } else { brand::INK_SOFT };
    div().font_family(FAMILY).text_size(px(size.round())).text_color(c(ink)).when(hook, |d| d.font_weight(FontWeight::SEMIBOLD)).child(text.into())
}

fn headline(text: impl Into<gpui::SharedString>, size: f32) -> gpui::Div {
    div().font_family(DISPLAY).font_weight(FontWeight::BLACK).text_size(px(size.round())).line_height(px((size * 1.05).round())).text_color(c(SELECTED)).child(text.into())
}

impl Studio {
    /// The welcome on its black stage, in the dark appearance's colours whatever the interface's, as its films are.
    pub fn welcome_view(&mut self, room: Size<Pixels>, cx: &mut Context<Self>) -> Option<AnyElement> {
        theme::on_black(|| self.welcome_laid(room, cx))
    }

    fn welcome_laid(&mut self, room: Size<Pixels>, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (width, height) = (f32::from(room.width), f32::from(room.height));
        let column = WORDS_WIDTH.min(width * WORDS_SHARE);
        let title = HEADLINE.min(column / HEADLINE_MEASURE);
        let demo = FILM_MOST.min(width - 2.0 * EDGE - GAP - column).min((height - 2.0 * FOOT) / WINDOW_SHAPE).max(0.0);
        let left = (width - demo - GAP - column) / 2.0;
        let right = left + demo + GAP;
        let w = self.welcome.as_mut()?;
        let play = &mut w.play;
        (play.size, play.middle) = ((width, height), (left + demo / 2.0) / width.max(1.0));
        let now = play.now();
        let (page, scroll) = (play.page, play.scroll(now, false));
        let last = page == MESSAGE;
        let opened_at = |p: i32| gift_of(p).and_then(|i| play.opened[i]);
        let opened = opened_at(page).is_some();
        let words = gift_of(page).zip(opened_at(page)).map_or(0.0, |(i, o)| settle(beat(now - o, unwrap::title(i), 0.8)));
        let from_opened = gift_of(play.from).is_none_or(|i| play.opened[i].is_some());
        let turn = play.turned(now, false);
        let (said, told_all) = (play.said(now, false), play.told_all(now, false));
        let cue = play.cue(now);
        let spot = direction::gift_spot(&direction::frame(&cue), cue.aspect).unwrap_or_default();
        let offset = (slot(play.staged(now)) - scroll) * height;
        let overture = play.overture.then_some(now);
        let from = play.from;
        let tags = [tr("A small gift"), tr("Another small gift"), tr("The huge gift"), tr("The mystery gift")];
        let titles = [tr("ONI's interface comes alive"), tr("Import your photo kit into ONI, with The Lens DB"), tr("Your digital photos, on film"), tr("Your Wrapped is here")];
        let films = oni_settings::VirtualStock::sheets().len();
        let leads = [
            (tr("Each photo glides from the gallery to the editor and on to the export: you always see where it comes from and where it goes."), String::new()),
            (tr("Search The Lens DB's catalogue for your bodies and lenses and add them to your Kit: ONI writes them into every photo you export."), String::new()),
            (
                tr("Pick a film in the editor: ONI renders your digital photo as if you had shot it on that film."),
                tr("{} films to choose from, in the editor's Film panel.").replacen("{}", &films.to_string(), 1),
            ),
            (tr("Your Wrapped tells your year in photos: your rolls, your favourite films and frames, the time you spent editing them."), String::new()),
        ];
        let mut sheet = div().id("welcome").absolute().inset_0().occlude().bg(c(brand::GROUND)).overflow_hidden();
        // The gift on the stage: its take's frame while it plays, its still while it is wrapped, as tall as the window.
        let shown = w.stage.clone().filter(|_| w.play.filmed.is_some()).or_else(|| w.still.and_then(|i| w.stills.get(i).cloned().flatten()));
        if let Some(picture) = shown {
            let size = picture.size(0);
            let across = height * size.width.0 as f32 / (size.height.0 as f32).max(1.0);
            let x = w.play.middle * width - across / 2.0;
            sheet = sheet.child(img(picture).absolute().left(px(x.round())).top(px(offset.round())).w(px(across.round())).h(px(height.round())).object_fit(ObjectFit::Fill));
        }
        let dark = |a: f32| brand::faded(brand::GROUND, a * FOOT_DARK);
        let fade = linear_gradient(180.0, linear_color_stop(dark(0.0), 0.0), linear_color_stop(dark(1.0), 1.0));
        sheet = sheet
            .child(div().absolute().left_0().right_0().top(px((offset + height - FOOT - FOOT_ABOVE * height).round())).h(px(((FOOT_ABOVE + FOOT_INTO) * height).round())).bg(fade))
            .child(div().absolute().left_0().right_0().top(px((offset + height - FOOT + FOOT_INTO * height).round())).h(px((FOOT - FOOT_INTO * height).round())).bg(dark(1.0)));
        if !opened && !last && spot[2] > 0.0 {
            let (x, y, w, h) = (spot[0] * width, spot[1] * height, spot[2] * width, spot[3] * height);
            let gift = div().id("gift").absolute().left(px(x.round())).top(px(y.round())).w(px(w.round())).h(px(h.round())).cursor_pointer();
            let gift = gift.role(Role::Button).aria_label(tags.get((page as usize).saturating_sub(1)).copied().unwrap_or_default());
            sheet = sheet.child(gift.child(crate::ds::geom::probe("gift")).on_click(cx.listener(|this, _e, _w, cx| this.welcome_open(cx))));
        }
        let welcome = self.welcome.as_ref()?;
        for p in (1..MESSAGE).filter(|p| *p != 2 || KIT_GIFT) {
            let (here, leaving) = (p == page, p != page && p == from);
            if !here && !leaving {
                continue;
            }
            let i = p as usize - 1;
            let told = if here { words } else if leaving && from_opened { 1.0 } else { 0.0 };
            let wrapped = if here { !opened } else { leaving && !from_opened };
            let screen = div().absolute().left_0().right_0().top(px(((slot(p) - scroll) * height).round())).h(px(height.round()));
            let block = |rise: f32| div().absolute().left(px(right.round())).w(px(column.round())).top(px((FOOT + rise).round()))
                .h(px((height - 2.0 * FOOT).round())).flex().flex_col().justify_center();
            let screen = screen.when(wrapped, |s| s.child(block(0.0).gap(px(8.0)).child(headline(tags[i], title)).child(says(tr("Click the gift or press Return to open it."), 15.0, false))));
            let film = welcome.demo.iter().chain(welcome.demo_from.iter()).find(|(g, _)| *g == i).map(|(_, p)| p.clone());
            let frame_h = demo * WINDOW_SHAPE;
            let frame = div().absolute().left(px(left.round())).w(px(demo.round())).h(px(frame_h.round())).top(px(((height - frame_h) / 2.0 + (1.0 - told) * RISE).round())).opacity(told);
            let frame = frame.rounded(radius_card()).bg(c(CANVAS)).border_1().border_color(c(brand::FRAME_EDGE)).overflow_hidden();
            let frame = frame.children(film.map(|f| img(f).size_full().object_fit(ObjectFit::Cover)));
            let frame = frame.id(SharedString::from(format!("welcome-film-{i}"))).role(Role::Image).aria_label(titles[i]);
            let (lead, text) = leads[i].clone();
            let mut said_here = block((1.0 - told) * RISE).gap(px(16.0)).opacity(told);
            said_here = said_here
                .child(div().text_size(px(theme::LABEL_SIZE)).font_family(FAMILY).font_weight(FontWeight::MEDIUM).text_color(c(TEXT_SECONDARY)).child(tags[i]))
                .child(headline(titles[i], title))
                .child(says(lead, 17.0, false))
                .when(!text.is_empty(), |d| d.child(says(text, 15.0, false)));
            if p == 2 {
                said_here = said_here.children(self.kit_gift(cx));
            }
            if p == 4 {
                let open = cap("open-wrapped", None, tr("Open My Wrapped"), theme::KEYCAP, true).on_click(cx.listener(|this, _e, _w, cx| {
                    if let Some(w) = this.welcome.as_mut() {
                        w.play.wrapped = true;
                    }
                    this.show_wrapped(cx);
                }));
                said_here = said_here.child(div().flex().child(open));
            }
            sheet = sheet.child(screen.when(told > 0.0, |s| s.child(frame).child(said_here)));
        }
        // The message, in two screens: its announcement alone on black, then why ONI is free, its tag and three keys.
        if last || from == MESSAGE {
            let screen = div().absolute().left_0().right_0().top(px(((slot(MESSAGE) - scroll) * height).round())).h(px(height.round()));
            let announce = div().absolute().left(px(EDGE)).right(px(EDGE)).top_0().bottom_0().flex().items_center().justify_center().opacity(1.0 - turn);
            let announce = announce.child(says(tr("I have a message for you"), 28.0, true).text_center());
            let letter_w = LETTER_WIDTH.min(width - 2.0 * EDGE);
            let mut letter = div().absolute().left(px(((width - letter_w) / 2.0).round())).w(px(letter_w.round())).top(px((FOOT + (1.0 - turn) * RISE).round())).h(px((height - 2.0 * FOOT).round()));
            letter = letter.flex().flex_col().justify_center().items_center().gap(px(24.0)).opacity(turn).text_center();
            let link = |id: &'static str, label: &str, url: &'static str| {
                cap(id, None, label, theme::KEYCAP, true).on_click(cx.listener(move |this, _e, _w, _cx| {
                    if this.welcome.as_ref().is_some_and(|_| told_all) {
                        oni_engine::system::open_url(url);
                    }
                }))
            };
            letter = letter
                .child(says(tr("You already paid for your film. You shouldn't have to pay just to look at it."), 28.0, true))
                .child(says(
                    why_free(),
                    17.0,
                    false,
                ))
                .child(headline(MADE_WITH, 64.0_f32.min(height * 0.075)))
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(link("instagram", tr("Follow ONI on Instagram"), INSTAGRAM))
                        .child(link("kofi", tr("Support ONI on Ko-fi"), DONATE))
                        .child(link("contest", tr("Enter the Contest"), CONTEST)),
                );
            sheet = sheet.child(screen.child(announce).when(turn > 0.0, |s| s.child(letter)));
        }
        if !last {
            let count = if KIT_GIFT { 4 } else { 3 };
            let at = slot(page) as usize;
            let marks = (0..count).map(|s| div().w(px(RAIL.0)).h(px(if s == at { RAIL.1 } else { RAIL.2 })).rounded_full().bg(c(if s == at { SELECTED } else { brand::INK_FAINT })));
            let rail = div().absolute().right(px(theme::SPACE_LG)).top_0().bottom_0().flex().flex_col().justify_center().gap(px(theme::SPACE_XS));
            let rail = rail.id("welcome-rail").role(Role::Label).aria_label(rail_label(at, count));
            sheet = sheet.child(rail.children(marks));
        }
        let commit = if last && !said {
            tr("Continue")
        } else if last {
            tr("Enter ONI")
        } else if !opened {
            tr("Open the Gift")
        } else if page == 4 {
            tr("Continue")
        } else {
            tr("Next Gift")
        };
        let mut foot = div().absolute().left(px(theme::SPACE_LG)).right(px(theme::SPACE_LG)).bottom(px(theme::SPACE_LG)).flex().items_center();
        if slot(page) > 0.0 {
            foot = foot.child(cap("welcome-back", None, tr("Back"), theme::KEYCAP, true).on_click(cx.listener(|this, _e, _w, cx| this.welcome_go(-1, false, cx))));
        }
        let on = cap("welcome-on", None, commit, theme::ACCENT, true);
        foot = foot.child(div().flex_1()).child(on.on_click(cx.listener(|this, _e, _w, cx| this.welcome_on(cx))));
        sheet = sheet.child(foot);
        if let Some(t) = overture {
            sheet = sheet.child(self.overture(t, height, cx));
        }
        let sheet = sheet.on_scroll(cx.listener(|this, e: &ScrollEvent, _w, cx| {
            let dy = f32::from(e.delta.pixel_delta(px(16.0)).y);
            if dy.abs() > 4.0 {
                this.welcome_go(if dy < 0.0 { 1 } else { -1 }, true, cx);
            }
        }));
        Some(sheet.into_any_element())
    }

    /// The overture: "ONI 1.6" on the 1.6 ground and face, turned into "ONI 2.0" on the welcome's black, then gliding
    /// up off the first gift; a press skips it.
    fn overture(&self, t: f32, height: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let come = glide(beat(t, 0.15, 0.3));
        let turned = glide(beat(t, TURNING, TURN));
        let new_face = t >= TURNING + TURN / 2.0;
        let roll = settle(beat(t, TURNING + 0.15, TURN));
        let gone = glide(beat(t, LEAVING, OVERTURE_END - LEAVING));
        let mix = |a: u32| (((a >> 16 & 0xff) as f32) * (1.0 - turned)) as u32;
        let grey = mix(GROUND_1_6);
        let ground = gpui::rgba((grey << 24 | grey << 16 | grey << 8) | (come * 255.0) as u32);
        let face = |d: gpui::Div| if new_face { d.font_family(DISPLAY).font_weight(FontWeight::BLACK) } else { d.font_family(OLD_FACE) };
        let line = MARK * 1.2;
        let figures = |text: &'static str, y: f32, a: f32| face(div().absolute().left_0().top(px(y.round())).opacity(a).child(text));
        let roller = div().relative().w(px((MARK * 1.9).round())).h(px(line.round())).overflow_hidden()
            .child(figures("1.6", -roll * line, 1.0 - roll))
            .child(figures("2.0", (1.0 - roll) * line, roll));
        let mark = div().flex().gap(px((MARK * 0.3).round())).text_size(px(MARK)).line_height(px(line.round())).text_color(c(SELECTED)).opacity(come);
        let mark = mark.child(face(div().child(oni_i18n::marked("ONI")))).child(roller);
        let veil = div().id("overture").absolute().left_0().right_0().top(px((-gone * height).round())).h(px(height.round())).bg(ground).flex().items_center().justify_center();
        veil.on_click(cx.listener(|this, _e, _w, cx| this.welcome_key("escape", cx))).child(mark)
    }
}

/// What a reader says of the rail: the screen shown among them.
fn rail_label(at: usize, count: usize) -> String {
    tr("Screen {} of {}").replacen("{}", &(at + 1).to_string(), 1).replacen("{}", &count.to_string(), 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rail counts its screens from one; twin: the screen shown is never read as its place from zero.
    #[test]
    fn the_rail_says_which_screen_stands_among_how_many() {
        assert_eq!(rail_label(1, 4), "Screen 2 of 4");
        assert_ne!(rail_label(0, 3), "Screen 0 of 3");
    }
}
