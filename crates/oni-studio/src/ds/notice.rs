//! The notice that passes: what a gesture could not do, or a step done with the key that takes it back. It slides in at
//! the bottom right of the view the hand works in, stays `LINGER` unread, held while the hand rests on it, and slides
//! out; a new notice takes its place and its whole time, the export's invitation riding above it for half of it.

use crate::ds::motion::{self, Tween};
use crate::ds::theme::{self, c, px};
use crate::ds::{Height, Tone, key_as};
use crate::studio::Studio;
use gpui::{AnyElement, Context, FontWeight, IntoElement, SharedString, Window, div, prelude::*};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// How long a notice stays unread, long enough to read two lines twice.
pub const LINGER: Duration = Duration::from_secs(8);

/// What a notice's key does to the studio.
type Act = Rc<dyn Fn(&mut Studio, &mut Window, &mut Context<Studio>)>;

/// A notice's one key beside Dismiss, as Show in Finder or Undo: its words and what it does.
#[derive(Clone)]
pub struct Action {
    pub label: SharedString,
    pub act: Act,
}

struct Notice {
    title: String,
    message: String,
    action: Option<Action>,
}

/// The notice shown, if any, and its life: the notices told, how far it has come in, when it came or the hand last left
/// it, whether the hand rests on it, since when it leaves, and the notice the invitation stands over.
pub struct Told {
    shown: Option<Notice>,
    serial: u64,
    come: Tween,
    rest: Option<Instant>,
    hovered: bool,
    leaving: Option<Instant>,
    invited: Option<u64>,
    armed: Cell<Option<Instant>>,
    /// Words said on the status line and what the line stood for as they were said, gone once it stands for another.
    said: Cell<Option<(String, String)>>,
}

impl Default for Told {
    fn default() -> Self {
        let armed = Cell::new(None);
        Told { shown: None, serial: 0, come: Tween::at_rest(0.0), rest: None, hovered: false, leaving: None, invited: None, armed, said: Cell::new(None) }
    }
}

impl Told {
    /// A notice: its title over its message, either of which may be empty, in place of the one shown, which keeps its
    /// place; none shown, it slides in.
    pub fn tell(&mut self, title: impl Into<String>, message: impl Into<String>) {
        let now = motion::now();
        if !self.is_some() {
            self.come.aim(1.0, motion::OVERLAY_IN.get(), motion::EASE_OUT, now);
        }
        self.serial += 1;
        self.shown = Some(Notice { title: title.into(), message: message.into(), action: None });
        (self.rest, self.leaving) = (Some(now), None);
    }

    /// The key that acts on what the notice shown names.
    pub fn act(&mut self, label: impl Into<SharedString>, act: impl Fn(&mut Studio, &mut Window, &mut Context<Studio>) + 'static) {
        if let Some(n) = &mut self.shown {
            n.action = Some(Action { label: label.into(), act: Rc::new(act) });
        }
    }

    /// Whether a notice stands, one on its way out counting none.
    pub fn is_some(&self) -> bool {
        self.shown.is_some() && self.leaving.is_none()
    }

    /// The words standing, its title before its message, as a check reads them.
    pub fn words(&self) -> Option<String> {
        let n = self.shown.as_ref().filter(|_| self.leaving.is_none())?;
        Some([n.title.as_str(), n.message.as_str()].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join("\n"))
    }

    /// The title standing and its key's words, as a check reads them.
    pub fn heading(&self) -> Option<(String, Option<String>)> {
        let n = self.shown.as_ref().filter(|_| self.leaving.is_none())?;
        Some((n.title.clone(), n.action.as_ref().map(|a| a.label.to_string())))
    }

    /// Which notice stands, so one told for a passing state is taken back alone once it passes.
    pub fn serial(&self) -> Option<u64> {
        self.is_some().then_some(self.serial)
    }

    /// The notice sent on its way out, as Dismiss and Escape do.
    pub fn dismiss(&mut self) {
        if self.is_some() {
            self.leave(motion::now());
        }
    }

    fn leave(&mut self, at: Instant) {
        self.leaving = Some(at);
        self.come.aim(0.0, motion::OVERLAY_OUT.get(), motion::EASE_OUT, at);
    }

    /// The hand on the notice or off it: while it rests there the notice stays, and its stay starts again as it leaves.
    pub fn hover(&mut self, over: bool) {
        self.hovered = over;
        if !over {
            self.rest = Some(motion::now());
        }
    }

    /// The export's invitation laid over the notice standing.
    pub fn invite(&mut self) {
        self.invited = self.is_some().then_some(self.serial);
    }

    pub fn uninvite(&mut self) {
        self.invited = None;
    }

    /// Short words for the status line in place of its own, standing while the line stands for `beside`, what it stood
    /// for as they were said: a short confirmation passes quietly, never raising a card.
    pub fn say(&mut self, words: impl Into<String>, beside: String) {
        self.said.set(Some((words.into(), beside)));
    }

    /// The words said, while the status line still stands for `beside`: read beside anything else they lapse, so the
    /// line coming back to the same words later never brings them back.
    pub fn said(&self, beside: &str) -> Option<String> {
        let said = self.said.take().filter(|(_, b)| b == beside);
        let words = said.as_ref().map(|(w, _)| w.clone());
        self.said.set(said);
        words
    }

    /// Whether the invitation stands: over its own notice, for half the notice's stay unread.
    pub fn invited(&self) -> bool {
        self.invited == Some(self.serial) && self.is_some()
    }

    /// The next moment the notice changes by itself: its invitation going, its stay over, its slide out done.
    fn wake(&self) -> Option<Instant> {
        if let Some(left) = self.leaving {
            return Some(left + motion::OVERLAY_OUT.get());
        }
        let rest = self.rest.filter(|_| self.shown.is_some() && !self.hovered)?;
        Some(if self.invited() { rest + LINGER / 2 } else { rest + LINGER })
    }

    /// What `now` changes: the invitation gone, the notice sent out, or gone once out; whether anything did.
    pub fn tick(&mut self, now: Instant) -> bool {
        let Some(at) = self.wake().filter(|at| now >= *at) else { return false };
        match (self.leaving, self.invited()) {
            (Some(_), _) => (self.shown, self.leaving) = (None, None),
            (None, true) => self.invited = None,
            (None, false) => self.leave(at),
        }
        true
    }
}

impl Studio {
    /// The notice over the bottom right of the view the hand works in, its invitation above it; a name in it shown
    /// without the marks that keep it out of the log.
    pub fn notice_view(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let told = &self.notice;
        let n = told.shown.as_ref()?;
        self.arm_notice(cx);
        let room = crate::ds::geom::get("card")?;
        let [x, y, w, h] = [room.origin.x, room.origin.y, room.size.width, room.size.height].map(|l| f32::from(l).round());
        let width = theme::NOTICE_WIDTH.min(w - 2.0 * theme::SPACE_LG).round();
        let title = (!n.title.is_empty()).then(|| {
            let words = div().text_size(px(theme::TITLE_SIZE)).line_height(px(theme::TITLE_LINE)).font_weight(FontWeight::SEMIBOLD);
            words.text_color(c(theme::TEXT)).child(oni_i18n::spoken(&n.title))
        });
        // The message is a note in the secondary ink, under its title or alone.
        let message = (!n.message.is_empty()).then(|| crate::ds::note(oni_i18n::spoken(&n.message), false));
        let words = div().flex().flex_col().gap(px(theme::SPACE_XXS)).children(title).children(message);
        let dismiss = key_as("notice-dismiss", oni_i18n::tr("Dismiss"), Tone::Keycap, Height::Regular);
        let dismiss = dismiss.on_click(cx.listener(|this, _e, _w, cx| {
            this.notice.dismiss();
            cx.notify();
        }));
        let action = n.action.clone().map(|a| {
            let key = key_as("notice-action", a.label.clone(), Tone::Accent, Height::Regular);
            key.on_click(cx.listener(move |this, _e, w, cx| {
                (a.act)(this, w, cx);
                this.notice.dismiss();
                cx.notify();
            }))
        });
        let keys = div().flex().justify_end().gap(px(theme::SPACE_SM)).child(dismiss).children(action);
        let card = crate::ds::outward(theme::PANEL, theme::radius_card(), 1.0).p(px(theme::SPACE_SM)).flex().flex_col().gap(px(theme::SPACE_SM));
        let card = card.w(px(width)).occlude().child(words).child(keys).child(crate::ds::geom::probe("notice"));
        let (label, help) = spoken(&n.title, &n.message);
        let card = card.id("notice-card").role(gpui::Role::Alert).aria_label(label).when_some(help, |d, help| d.aria_description(help));
        let invite = told.invited().then(|| self.invite_view(cx)).flatten();
        let invite = invite.map(|i| crate::ds::outward(theme::PANEL, theme::radius_card(), 1.0).w(px(width)).p(px(theme::SPACE_SM)).occlude().child(i));
        // Slid in from the view's edge and faded in as it comes, back out as it leaves.
        let now = motion::now();
        let come = motion::Shown { at: told.come.at(now), moving: told.come.moving(now) };
        let right = theme::SPACE_LG - (1.0 - come.at) * theme::NOTICE_SLIDE;
        let stack = div().id("notice").absolute().bottom(px(theme::SPACE_LG)).right(px(right.round())).opacity(come.at.clamp(0.0, 1.0));
        let stack = stack.flex().flex_col().gap(px(theme::SPACE_SM)).children(invite).child(card).children(come.frames());
        let stack = stack.on_hover(cx.listener(|this, over: &bool, _w, cx| {
            this.notice.hover(*over);
            cx.notify();
        }));
        // Laid on the card it passes over, in window points, every press beside it reaching the view under it.
        Some(div().absolute().left(px(x)).top(px(y)).w(px(w)).h(px(h)).child(stack).into_any_element())
    }

    /// The notice's next change by itself waited for, once for each moment it falls on.
    fn arm_notice(&self, cx: &Context<Self>) {
        let Some(at) = self.notice.wake() else { return };
        if self.notice.armed.replace(Some(at)) == Some(at) {
            return;
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(at.saturating_duration_since(motion::now())).await;
            let _ = this.update(cx, |this, cx| {
                if this.notice.tick(motion::now()) {
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

/// What a reader hears of a notice: its title, else its message, which a title leaves as its help.
fn spoken(title: &str, message: &str) -> (String, Option<String>) {
    let (title, message) = (oni_i18n::spoken(title), oni_i18n::spoken(message));
    match title.is_empty() {
        true => (message, None),
        false => (title, Some(message).filter(|m| !m.is_empty())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A notice is heard by its title with its message as help, by its message alone where it has no title; twin: a
    /// notice with no title never speaks an empty name.
    #[test]
    fn a_notice_is_heard_by_its_title_then_its_message() {
        assert_eq!(spoken("Paste to Roll", "Settings pasted."), ("Paste to Roll".into(), Some("Settings pasted.".into())));
        assert_eq!(spoken("Exported", ""), ("Exported".into(), None));
        assert_eq!(spoken("", "Settings pasted."), ("Settings pasted.".into(), None));
    }

    fn told() -> (Told, Instant) {
        let mut t = Told::default();
        t.tell("Paste to Roll", "Settings pasted on 3 photos of the roll.");
        let came = t.rest.unwrap();
        (t, came)
    }

    #[test]
    fn a_notice_unread_leaves_after_its_stay_and_is_gone_once_slid_out() {
        let (mut t, came) = told();
        assert!(!t.tick(came + LINGER - Duration::from_millis(1)) && t.is_some(), "it stays its whole time");
        assert!(t.tick(came + LINGER) && !t.is_some() && t.shown.is_some(), "then it slides out, still laid");
        assert!(t.tick(came + LINGER + motion::OVERLAY_OUT.get()) && t.shown.is_none(), "and is gone once out");
        // The twin: a notice the hand rests on would still stand past its stay.
        let (mut kept, came) = told();
        kept.hover(true);
        assert!(!kept.tick(came + LINGER * 2) && kept.is_some(), "the hand resting on it holds it");
    }

    #[test]
    fn the_hand_leaving_starts_its_stay_again() {
        let (mut t, _) = told();
        t.hover(true);
        t.hover(false);
        let left = t.rest.unwrap();
        assert!(!t.tick(left + LINGER - Duration::from_millis(1)) && t.is_some(), "a fresh stay from the moment the hand left");
        assert!(t.tick(left + LINGER) && !t.is_some(), "twin: and it ends that stay");
    }

    #[test]
    fn a_new_notice_takes_the_place_and_the_whole_time() {
        let (mut t, came) = told();
        t.tell("", "ONI Trash Is Empty");
        let again = t.rest.unwrap();
        assert!(again >= came && t.words().as_deref() == Some("ONI Trash Is Empty"), "the new words stand alone");
        assert!(!t.tick(again + LINGER - Duration::from_millis(1)), "its own stay, counted from it");
        t.dismiss();
        assert!(!t.is_some() && t.words().is_none(), "dismissed, it counts as gone on its way out");
    }

    #[test]
    fn words_said_stand_while_the_line_stands_for_what_they_were_said_beside() {
        let mut t = Told::default();
        t.say("The kept edits are saved.", "A.tif\u{1}3".into());
        assert_eq!(t.said("A.tif\u{1}3").as_deref(), Some("The kept edits are saved."), "they stand beside the picture they were said on");
        assert_eq!(t.said("A.tif\u{1}4"), None, "twin: the next picture landed takes them away");
        assert!(!t.is_some() && t.words().is_none(), "and no card is raised for them");
    }

    #[test]
    fn words_said_lapse_once_the_line_moves_and_never_come_back_with_its_words() {
        let mut t = Told::default();
        t.say("The kept edits are saved.", "40 photos".into());
        assert_eq!(t.said("40 photos").as_deref(), Some("The kept edits are saved."));
        assert_eq!(t.said("40 photos").as_deref(), Some("The kept edits are saved."), "twin: read again on a line that never moved, they stand");
        assert_eq!(t.said("DSC_6432.NEF"), None, "a photo picked: the line stands for it");
        assert_eq!(t.said("40 photos"), None, "the same words back later bring nothing said before");
    }

    #[test]
    fn the_invitation_leaves_at_half_the_stay_the_notice_stays() {
        let (mut t, came) = told();
        t.invite();
        assert!(t.invited());
        assert!(t.tick(came + LINGER / 2) && !t.invited() && t.is_some(), "the invitation goes first");
        assert!(t.tick(came + LINGER) && !t.is_some(), "twin: the notice keeps its own stay");
    }

    #[test]
    fn a_notice_slides_in_and_out() {
        let (mut t, came) = told();
        let half_in = t.come.at(came + motion::OVERLAY_IN.full() / 2);
        assert!(motion::reduced() || (half_in > 0.0 && half_in < 1.0), "halfway in it has not yet come: {half_in}");
        assert_eq!(t.come.at(came + motion::OVERLAY_IN.full()), 1.0, "in place once its pace is over");
        t.tick(came + LINGER);
        assert_eq!(t.come.at(came + LINGER + motion::OVERLAY_OUT.full()), 0.0, "slid out once leaving is over");
        // The twin: a notice laid at once stands whole halfway in, which the check above refuses.
        let laid = Tween::at_rest(1.0).at(came + motion::OVERLAY_IN.full() / 2);
        assert!(!(laid > 0.0 && laid < 1.0), "a notice laid at once fails the check: {laid}");
    }
}
