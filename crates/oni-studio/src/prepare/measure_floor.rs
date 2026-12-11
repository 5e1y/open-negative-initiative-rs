//! Prepare the Roll's card while it measures: the bank of scanner screens the frames pass on, the place, the frame's
//! negative and its three channels morphing into the next's, the roll summed so far with its ends; dark until one lands.

use crate::ds::geom;
use crate::ds::theme::{self, px};
use crate::editor::histogram::screen;
use crate::prepare::trace::Drawn;
use crate::studio::Studio;
use gpui::{AnyElement, Bounds, Context, Div, FontWeight, Hsla, IntoElement, ObjectFit, PathBuilder, Pixels, Point, Window, canvas, div, img, point, prelude::*};
use oni_i18n::{tr, trn};

const FLOOR: &str = "prepare-floor";

/// The bank's lengths in a card's room: its width, the negative's screen, a channel's and the roll's, whole points.
#[derive(Debug, PartialEq)]
pub struct Bank {
    pub width: f32,
    pub line: f32,
    pub negative: (f32, f32),
    pub channel: (f32, f32),
    pub roll: f32,
}

impl Bank {
    /// The widest bank `room` takes, never past `CRT_BANK`, and never taller than the room.
    pub fn in_room(room: (f32, f32)) -> Bank {
        let (gap, line) = (theme::CRT_GAP, theme::CRT_LABEL_SIZE + 2.0 * theme::CRT_GAP);
        let tall = (room.1 - line - 2.0 * gap) / (1.0 + theme::ROLL_SHARE) / theme::NEGATIVE_RATIO / theme::NEGATIVE_SHARE + gap;
        let width = room.0.min(theme::CRT_BANK).min(tall).max(0.0).floor();
        let negative_w = ((width - gap) * theme::NEGATIVE_SHARE).floor();
        let negative_h = (negative_w * theme::NEGATIVE_RATIO).floor();
        let channel = ((width - gap - negative_w).max(0.0), ((negative_h - 2.0 * gap) / 3.0).floor().max(0.0));
        Bank { width, line, negative: (negative_w, negative_h), channel, roll: (negative_h * theme::ROLL_SHARE).floor() }
    }
}

/// The place line: the frame read of the frames asked, both on two digits.
pub fn frame_line(progress: Option<(usize, usize)>) -> String {
    match progress {
        Some((done, total)) if done > 0 => oni_i18n::tr!("FRAME {at}/{count}", at = format!("{done:02}"), count = format!("{total:02}")),
        Some((_, total)) => oni_i18n::tr!("FRAME {at}/{count}", at = "--", count = format!("{total:02}")),
        None => tr("FRAME --/--").to_string(),
    }
}

/// A line on the glass in the phosphor's ink.
fn crt_line(text: impl Into<gpui::SharedString>) -> Div {
    let line = div().font_family(theme::FAMILY).text_size(px(theme::CRT_LABEL_SIZE)).font_weight(FontWeight::MEDIUM);
    line.line_height(px(theme::CRT_LABEL_SIZE)).text_color(theme::hex(theme::LCD_INK)).whitespace_nowrap().child(text.into())
}

fn ink(alpha: f32) -> Hsla {
    let mut ink: Hsla = theme::hex(theme::LCD_INK).into();
    ink.a *= alpha;
    ink
}

/// The scanlines over a screen's glass.
fn scanlines() -> impl IntoElement {
    canvas(|_, _, _| (), |b: Bounds<Pixels>, (), window: &mut Window, _| {
        let rows = (f32::from(b.size.height) / theme::SCANLINE_PITCH) as usize;
        for i in 0..rows {
            let at = point(b.origin.x, b.origin.y + gpui::px(i as f32 * theme::SCANLINE_PITCH));
            window.paint_quad(gpui::fill(Bounds::new(at, gpui::size(b.size.width, gpui::px(1.0))), theme::hex(theme::SCANLINE)));
        }
    })
    .absolute()
    .inset_0()
}

fn stroked(window: &mut Window, line: &[Point<Pixels>], width: f32, colour: Hsla) {
    let Some((first, rest)) = line.split_first() else { return };
    let mut path = PathBuilder::stroke(gpui::px(width));
    path.move_to(*first);
    rest.iter().for_each(|p| path.line_to(*p));
    if let Ok(path) = path.build() {
        window.paint_path(path, colour);
    }
}

/// One channel of a histogram in phosphor: the frames before as fading echoes, its area, its edge in its halos and its
/// core; `ended`, the roll's black and white too, what lies past them dimmed. Nothing while it is dark.
fn phosphor(curve: Option<Drawn>, channel: usize, echoes: Vec<(Drawn, f32)>, ended: bool) -> impl IntoElement {
    canvas(|_, _, _| (), move |b: Bounds<Pixels>, (), window: &mut Window, _| {
        let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
        let at = |x: f32, y: f32| point(b.origin.x + gpui::px(x), b.origin.y + gpui::px(y));
        let edge = |d: &Drawn| -> Vec<Point<Pixels>> {
            let last = d.bins.len().saturating_sub(1).max(1) as f32;
            d.bins.iter().enumerate().map(|(i, v)| at(i as f32 / last * w, h * (1.0 - v[channel].clamp(0.0, 1.0)))).collect()
        };
        for (d, fade) in &echoes {
            stroked(window, &edge(d), 1.0, ink(theme::CRT_ECHO * fade));
        }
        let Some(d) = &curve else { return };
        let line = edge(d);
        let mut area = PathBuilder::fill();
        area.move_to(at(0.0, h));
        line.iter().for_each(|p| area.line_to(*p));
        area.line_to(at(w, h));
        area.close();
        if let Ok(area) = area.build() {
            window.paint_path(area, ink(theme::CRT_AREA));
        }
        for (width, strength) in theme::CRT_GLOW {
            stroked(window, &line, width, ink(strength));
        }
        stroked(window, &line, theme::CRT_TRACE, ink(1.0));
        let Some(ends) = d.ends.filter(|_| ended) else { return };
        let [black, white] = ends[channel].map(|v| v.clamp(0.0, 1.0) * w);
        let band = |x0: f32, x1: f32, colour: Hsla, window: &mut Window| {
            window.paint_quad(gpui::fill(Bounds::new(at(x0, 0.0), gpui::size(gpui::px((x1 - x0).max(0.0)), b.size.height)), colour));
        };
        let mut dim: Hsla = theme::glass();
        dim.a = theme::CRT_CLIPPED;
        band(0.0, black, dim, window);
        band(white, w, dim, window);
        let near = theme::CRT_GLOW[1];
        for x in [black, white] {
            band(x - near.0 / 2.0, x + near.0 / 2.0, ink(near.1), window);
            band(x - 0.5, x + 0.5, ink(theme::CRT_END), window);
        }
    })
    .absolute()
    .inset_0()
}

/// A screen of the bank, `w` by `h`, its content laid in from its edge, its scanlines over all.
fn crt(w: f32, h: f32, content: impl IntoElement) -> Div {
    let inside = div().absolute().inset_0().p(px(theme::CRT_GAP)).child(content);
    screen(w, h, false, [inside.into_any_element(), scanlines().into_any_element()])
}

impl Studio {
    /// The bank of screens, centred in the card.
    pub fn measure_floor(&self, _cx: &Context<Self>) -> AnyElement {
        let room = geom::get(FLOOR).map_or((theme::CRT_BANK, theme::CRT_BANK), |b| (f32::from(b.size.width), f32::from(b.size.height)));
        let bank = Bank::in_room(room);
        let f = &self.prepare.floor;
        let (frame, roll, trail) = f.shown();
        let lit = frame.is_some();
        let name = if lit { f.name.to_uppercase() } else { tr("Reading the first frame…").to_uppercase() };
        let place = div().flex().justify_between().gap(px(theme::CRT_GAP)).child(crt_line(frame_line(self.prepare.progress)));
        let place = crt(bank.width, bank.line, place.child(crt_line(name).min_w_0().truncate()));
        let over = f.k();
        let negatives = f.negatives.iter().enumerate().filter_map(|(i, n)| n.clone().map(|n| (i, n)));
        let pictures = negatives.map(|(i, n)| img(n).absolute().inset_0().object_fit(ObjectFit::Contain).opacity(if i == 1 { over } else { 1.0 }));
        let negative = crt(bank.negative.0, bank.negative.1, div().relative().size_full().children(pictures));
        let letters = [tr("R"), tr("G"), tr("B")];
        let channel = |c: usize| {
            let echoes = trail.iter().map(|(d, fade)| (d.clone(), *fade)).collect();
            let traced = div().relative().size_full().child(phosphor(frame.clone(), c, echoes, false)).child(crt_line(letters[c]).absolute().top_0().left_0());
            crt(bank.channel.0, bank.channel.1, traced)
        };
        let channels = div().flex().flex_col().gap(px(theme::CRT_GAP)).children((0..3).map(channel));
        let middle = div().flex().gap(px(theme::CRT_GAP)).child(negative).child(channels);
        let roll_line = if roll.is_some() { trn("ROLL · {n} FRAME", "ROLL · {n} FRAMES", f.voted as u64) } else { tr("ROLL").to_string() };
        let band = |c: usize| {
            let trace = div().relative().flex_1().h_full().child(phosphor(roll.clone(), c, Vec::new(), true));
            div().flex().flex_1().gap(px(theme::CRT_GAP)).child(crt_line(letters[c]).w(px(2.0 * theme::CRT_GAP))).child(trace)
        };
        let bands = div().flex().flex_col().size_full().gap(px(theme::CRT_GAP)).child(crt_line(roll_line)).children((0..3).map(band));
        let column = div().flex().flex_col().gap(px(theme::CRT_GAP)).child(place).child(middle).child(crt(bank.width, bank.roll, bands));
        let room = div().id(FLOOR).relative().size_full().flex().items_center().justify_center().child(geom::anchor(FLOOR)).child(column);
        room.children(f.moving().then(crate::ds::motion::next_frame)).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bank stands at its widest in a wide card and shrinks to fit a short one, every length whole; twin: laid by the
    /// width alone, a short card's bank would spill past its foot.
    #[test]
    fn the_bank_fits_its_card_in_whole_points() {
        let wide = Bank::in_room((1200.0, 900.0));
        assert_eq!(wide.width, theme::CRT_BANK);
        assert_eq!(wide.negative, (427.0, 284.0));
        let tall = |b: &Bank| b.line + b.negative.1 + b.roll + 2.0 * theme::CRT_GAP;
        let short = Bank::in_room((1200.0, 400.0));
        assert!(tall(&short) <= 400.0 && short.width < theme::CRT_BANK, "{short:?}");
        for v in [short.width, short.negative.0, short.negative.1, short.channel.0, short.channel.1, short.roll] {
            assert_eq!(v, v.round());
        }
        let by_width = Bank::in_room((1200.0, 10_000.0));
        assert!(tall(&by_width) > 400.0, "twin: the width alone overflows a short card");
        assert_eq!(frame_line(Some((3, 24))), "FRAME 03/24");
        assert_eq!(frame_line(Some((0, 24))), "FRAME --/24");
    }
}
