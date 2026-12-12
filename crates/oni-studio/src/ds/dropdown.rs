//! A short menu dropped under the key that opened it, laid from the menu's own lines and probed as the key's name and
//! `-menu`: it holds the keys while it stands, the arrows or the hand lighting a line, Return or Space choosing it and
//! Escape closing it, the keys then handed back; a line pressed hands back its place, a press beside it closes it.

use crate::ds::geom;
use crate::ds::keycap::focus;
use crate::ds::menu::{self, Line};
use crate::ds::theme::{self, px};
use gpui::{AnyElement, Anchor, App, Bounds, FocusHandle, KeyDownEvent, Pixels, Window, anchored, deferred, point, prelude::*};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

/// What a line chosen asks, handed its place.
pub type Chosen = Rc<dyn Fn(usize, &mut Window, &mut App)>;
/// What Escape, or a press beside the menu and its opener, asks.
pub type Closed = Rc<dyn Fn(&mut Window, &mut App)>;

/// One opening of a dropdown: its number, so its fade plays once, the line lit, the keys it holds and where they stood.
#[derive(Clone)]
pub struct Dropped {
    serial: u64,
    lit: Rc<Cell<Option<usize>>>,
    keys: FocusHandle,
    back: Option<FocusHandle>,
}

static OPENINGS: AtomicU64 = AtomicU64::new(0);

impl Dropped {
    /// A dropdown opened, taking the keys from wherever they stood.
    pub fn new(window: &mut Window, cx: &mut App) -> Dropped {
        let (keys, back) = (cx.focus_handle(), window.focused(cx));
        window.focus(&keys, cx);
        Dropped { serial: OPENINGS.fetch_add(1, Ordering::Relaxed), lit: Rc::default(), keys, back }
    }

    /// The keys handed back where they stood, while the menu still holds them.
    pub fn hand_back(&self, window: &mut Window, cx: &mut App) {
        if self.keys.is_focused(window) {
            match &self.back {
                Some(back) => window.focus(back, cx),
                None => focus::give_back(window, cx),
            }
        }
    }

    /// `key` on the menu, whose lines `reach` says in reach: whether it was the menu's.
    fn key(&self, key: &str, reach: &[bool], window: &mut Window, cx: &mut App, (chosen, closed): (&Chosen, &Closed)) -> bool {
        match asked(key, self.lit.get(), reach) {
            Asked::Lit(lit) => self.lit.set(lit),
            Asked::Chosen(i) => {
                self.hand_back(window, cx);
                chosen(i, window, cx);
            }
            Asked::Closed => {
                self.hand_back(window, cx);
                closed(window, cx);
            }
            Asked::Held => {}
            Asked::Not => return false,
        }
        window.refresh();
        true
    }
}

/// What a key asks of a menu.
#[derive(Debug, PartialEq)]
enum Asked {
    Lit(Option<usize>),
    Chosen(usize),
    Closed,
    /// Taken, nothing done: ← and → open no submenu here, and Return finds no line in reach lit.
    Held,
    Not,
}

/// The arrows walk the lines from `lit`, Return or Space chooses the one lit where it is in `reach`, Escape closes.
fn asked(key: &str, lit: Option<usize>, reach: &[bool]) -> Asked {
    match key {
        "down" | "up" => Asked::Lit(menu::stepped(lit, if key == "down" { 1 } else { -1 }, reach.len())),
        "enter" | "space" => lit.filter(|i| reach.get(*i) == Some(&true)).map_or(Asked::Held, Asked::Chosen),
        "escape" => Asked::Closed,
        "left" | "right" => Asked::Held,
        _ => Asked::Not,
    }
}

/// `lines` dropped under `opener`, at least `wide` across, its `corner` on the opener's, as `dropped` opened them; `id`
/// names each line for a script. A line out of reach takes no choice; a ruled one has a rule above.
pub fn dropdown(id: &str, lines: &[Line], (opener, wide, corner): (Bounds<Pixels>, f32, Anchor), dropped: &Dropped, chosen: Chosen, closed: Closed) -> AnyElement {
    let lead = menu::lead(&lines.iter().map(|l| (l, false)).collect::<Vec<_>>());
    let mut rows: Vec<AnyElement> = Vec::with_capacity(lines.len());
    for (i, line) in lines.iter().enumerate() {
        if line.rule && i > 0 {
            rows.push(menu::divider().into_any_element());
        }
        let lit = dropped.lit.clone();
        let entry = menu::entry(format!("{id}-{i}"), line, lead, menu::mark(line), lit.get() == Some(i));
        let entry = entry.on_mouse_move(move |_e, window, _cx| {
            if lit.replace(Some(i)) != Some(i) {
                window.refresh();
            }
        });
        let entry = match line.off {
            true => entry,
            false => {
                let (chosen, dropped) = (chosen.clone(), dropped.clone());
                entry.cursor_pointer().on_click(move |_e, window, cx| {
                    dropped.hand_back(window, cx);
                    chosen(i, window, cx);
                })
            }
        };
        rows.push(entry.into_any_element());
    }
    let wide = wide.max(f32::from(opener.size.width).round());
    let panel = menu::surface(format!("{id}-menu")).min_w(px(wide)).track_focus(&dropped.keys).children(rows).child(geom::probe(format!("{id}-menu")));
    let reach: Vec<bool> = lines.iter().map(|l| !l.off).collect();
    let (held, asked) = (dropped.clone(), (chosen, closed.clone()));
    let panel = panel.on_key_down(move |e: &KeyDownEvent, window, cx| {
        let k = &e.keystroke;
        if !(k.modifiers.platform || k.modifiers.control || k.modifiers.alt) && held.key(&k.key, &reach, window, cx, (&asked.0, &asked.1)) {
            cx.stop_propagation();
        }
    });
    let held = dropped.clone();
    let panel = panel.on_mouse_down_out(move |e, window, cx| {
        if !opener.contains(&e.position) {
            held.hand_back(window, cx);
            closed(window, cx);
        }
    });
    let x = match corner {
        Anchor::TopRight | Anchor::BottomRight | Anchor::RightCenter => opener.right(),
        _ => opener.left(),
    };
    let at = point(x, opener.bottom() + px(theme::SPACE_XXS));
    deferred(anchored().anchor(corner).position(at).snap_to_window().child(menu::fading(panel, dropped.serial))).with_priority(1).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_walk_the_lines_choose_the_one_lit_in_reach_and_escape_closes() {
        let reach = [true, false, true];
        assert_eq!(asked("down", None, &reach), Asked::Lit(Some(0)), "down from none lights the first line");
        assert_eq!(asked("up", None, &reach), Asked::Lit(Some(2)), "up from none lights the last");
        assert_eq!(asked("enter", Some(2), &reach), Asked::Chosen(2));
        assert_eq!(asked("space", Some(0), &reach), Asked::Chosen(0));
        assert_eq!(asked("escape", Some(0), &reach), Asked::Closed);
        assert_eq!(asked("enter", None, &reach), Asked::Held, "Return with none lit chooses nothing");
        assert_eq!(asked("a", Some(0), &reach), Asked::Not, "a letter is left to whatever holds the keys behind");
        // Twin: a line out of reach, lit by the arrows, is never chosen.
        assert_ne!(asked("enter", Some(1), &reach), Asked::Chosen(1));
    }
}
