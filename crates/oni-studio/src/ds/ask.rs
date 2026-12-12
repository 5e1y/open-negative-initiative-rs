//! A question as a sheet: its title in a section's face, its message, then Cancel at the left and its keys apart at the
//! right, the confirm an accent keycap and Return's, a destructive key red under the hand or the keyboard and set apart.

use crate::ds::keycap::{self, Height, Tone};
use crate::ds::theme::{self, c, px};
use gpui::{
    App, Div, FontWeight, InteractiveElement, ParentElement, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder,
};
use std::rc::Rc;

/// A question's card, as wide as a short message reads; a choice whose keys say more takes a sheet's width.
const WIDTH: f32 = 360.0;
const WIDE: f32 = theme::SHEET_WIDTH;

/// What a key of a question does: the confirm is Return's and tinted, a destructive key red and deaf to Return, an
/// option neutral and deaf to Return, so no choice is made by reflex.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Confirm,
    Destructive,
    Option,
}

/// A question as the sheet lays it: Cancel drawn first where it has one, then its keys.
pub struct Question<'a> {
    pub title: &'a str,
    pub message: &'a str,
    pub cancel: Option<&'a str>,
    pub keys: &'a [(String, Role)],
    pub wide: bool,
}

/// The key Return presses: the confirm, none where no key confirms.
pub fn default_key(keys: &[(String, Role)]) -> Option<usize> {
    keys.iter().position(|(_, role)| *role == Role::Confirm)
}

/// The answer a key gives: its place among the keys, none for Cancel.
pub type Answered = Rc<dyn Fn(Option<usize>, &mut Window, &mut App)>;

/// The question over the window's veil; a question whose confirm is a keycap has every key a keycap on the sheet's face,
/// one with none keeps them flat.
pub fn sheet(q: &Question, answered: Answered) -> Stateful<Div> {
    let capped = default_key(q.keys).is_some();
    let key = |id: String, label: &str, role: Role, at: Option<usize>| {
        let pressed = answered.clone();
        ask_key(id, label, role, capped).on_click(move |_e, window, cx| pressed(at, window, cx))
    };
    let cancel = q.cancel.map(|words| key("ask-cancel".into(), words, Role::Option, None));
    // A key that removes stands apart from the key before it and the key after it.
    let destructive = |i: usize| q.keys.get(i).is_some_and(|(_, role)| *role == Role::Destructive);
    let keys = q.keys.iter().enumerate().map(|(i, (words, role))| {
        let apart = i > 0 && (destructive(i) || destructive(i - 1));
        div().when(apart, |d| d.pl(px(theme::SPACE_MD - theme::SPACE_SM))).child(key(format!("ask-key-{i}"), words, *role, Some(i)))
    });
    let foot = div().flex().items_center().gap(px(theme::SPACE_SM)).children(cancel).child(div().flex_1()).children(keys);
    let title = div().text_size(px(theme::TITLE_SIZE)).line_height(px(theme::TITLE_LINE)).font_weight(FontWeight::SEMIBOLD).text_color(c(theme::TEXT));
    let message = (!q.message.is_empty()).then(|| crate::ds::note(q.message.to_string(), false));
    let card = crate::ds::outward(theme::PANEL, theme::radius_card(), 1.0).id("ask-card").w(px(if q.wide { WIDE } else { WIDTH })).max_h_full();
    let card = card.flex().flex_col().gap(px(theme::SPACE_MD)).p(px(theme::SPACE_LG)).child(title.child(q.title.to_string()));
    crate::ds::veil("ask-veil", card.children(message).child(foot))
}

/// One key of a question: a keycap where the question is capped, the confirm on the accent's face and the others on the
/// sheet's; else a flat key. A destructive key shows its red only under the hand or holding the keyboard.
fn ask_key(id: String, label: &str, role: Role, capped: bool) -> Stateful<Div> {
    let reached = role == Role::Destructive && {
        let t = keycap::touch(&id, true);
        t.over || t.held || keycap::focus::holds(&id)
    };
    let key = match capped {
        true => keycap::cap(SharedString::from(id), None, label, if role == Role::Confirm { theme::ACCENT } else { theme::PANEL }, true),
        false => keycap::key_as(SharedString::from(id), label.to_string(), Tone::Keycap, Height::Large),
    };
    key.when(reached, |d| d.text_color(c(theme::DESTRUCTIVE)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(roles: &[Role]) -> Vec<(String, Role)> {
        roles.iter().map(|r| (format!("{r:?}"), *r)).collect()
    }

    #[test]
    fn return_presses_the_confirm_and_never_a_destructive_key_or_an_option() {
        assert_eq!(default_key(&keys(&[Role::Option, Role::Confirm])), Some(1), "quitting's layout: Return is Cancel's");
        assert_eq!(default_key(&keys(&[Role::Confirm])), Some(0));
        assert_eq!(default_key(&keys(&[Role::Destructive])), None, "a destructive key takes no Return");
        // Twin: a question of options alone has no default, so no choice is a reflex.
        assert_eq!(default_key(&keys(&[Role::Option, Role::Option])), None);
    }

    #[test]
    fn a_destructive_key_holding_the_keyboard_turns_red_as_under_the_hand() {
        let ink = |role| theme::on_black(|| ask_key("ask-key-test".into(), "Discard", role, true).style().text.color);
        let red = Some(theme::on_black(|| c(theme::DESTRUCTIVE)));
        keycap::focus::held_by(Some("ask-key-test"));
        assert_eq!(ink(Role::Destructive), red, "reached by Tab, it says it destroys");
        assert_ne!(ink(Role::Option), red, "an option holding it keeps its ink");
        // Twin: the keyboard gone from it, its words go back to the plain ink.
        keycap::focus::held_by(None);
        assert_ne!(ink(Role::Destructive), red);
    }
}
