//! A switch, its words after it: the slider's knob sliding on a lively spring in a slot sunk to the canvas, the slot lit
//! up to it while on, a lamp at rest where it leaves while off; the knob grows under the hand as a slider's, and a flip
//! clicks.

use crate::app::clicks;
use crate::ds::geom::probe;
use crate::ds::keycap::{self, sense};
use crate::ds::motion;
use crate::ds::rail;
use crate::ds::theme::{self, c, px};
use gpui::{
    BoxShadow, Div, InteractiveElement, ParentElement, Role, SharedString, Stateful, StatefulInteractiveElement, Styled, Toggled, div, point,
    prelude::FluentBuilder,
};

/// A switch within reach, on, off, or none where the photos it turns stand apart, its knob then halfway.
pub fn switch(id: impl Into<SharedString>, label: impl Into<SharedString>, on: impl Into<Option<bool>>) -> Stateful<Div> {
    switch_as(id, label, on, true)
}

/// A switch, faded and still out of reach.
pub fn switch_as(id: impl Into<SharedString>, label: impl Into<SharedString>, on: impl Into<Option<bool>>, enabled: bool) -> Stateful<Div> {
    let (id, on) = (id.into(), on.into());
    let (height, slot, travel) = (theme::SLIDER_HEIGHT, theme::SWITCH_SLOT, theme::SWITCH_TRAVEL);
    let hand = format!("{id}-knob");
    let (along, shown) = slid(&id, on);
    let groove = |d: Div| d.absolute().top(px((height - slot) / 2.0)).h(px(slot)).rounded_full();
    let lip = BoxShadow { color: c(theme::WELL_LIP.0), offset: point(px(0.0), px(1.0)), blur_radius: px(0.0), spread_radius: px(0.0), inset: false };
    let ground = groove(div()).left_0().right_0().bg(c(theme::CANVAS)).shadow(vec![lip]);
    let lit = groove(div()).left_0().w(px(theme::KNOB_WIDTH / 2.0 + along)).bg(c(theme::LATCH));
    let lamp = crate::ds::lamp(false).absolute().left(px(theme::KNOB_WIDTH + (travel - theme::LAMP) / 2.0)).top(px((height - theme::LAMP) / 2.0));
    // The tabs' hollow: its edge and the shade under its rim lie over what it holds.
    let rim = BoxShadow { color: c(theme::TABS_SHADE), offset: point(px(0.0), px(theme::TABS_DROP)), blur_radius: px(theme::TABS_REACH), spread_radius: px(0.0), inset: true };
    let shade = groove(div()).left_0().right_0().border_1().border_color(c(theme::WELL_EDGE)).shadow(vec![rim]);
    let over = keycap::touch(&hand, enabled).over;
    let knob = div().absolute().top_0().left(px(theme::KNOB_WIDTH / 2.0 + along)).child(rail::handle(&hand, c(theme::KEYCAP), over));
    let switch = div().relative().flex_none().w(px(theme::KNOB_WIDTH + travel)).h(px(height));
    let switch = switch.child(ground).child(lit).child(lamp).child(shade).child(knob).children(shown.frames());
    let switch = switch.when(enabled, |d| d.child(sense(hand.into(), false)).child(keycap::focus::ring(id.clone(), px(height / 2.0), false)));
    let label: SharedString = label.into();
    // The row hugs its switch and its words, so a press beside them in a column flips nothing; words too long for the
    // room wrap inside it, the switch beside their first line.
    let words = div().min_w_0().min_h(px(height)).flex().flex_col().justify_center().child(label.clone());
    let row = div().id(id.clone()).relative().self_start().max_w_full().flex().items_start().gap(px(theme::SPACE_SM)).child(switch).child(words);
    let toggled = on.map_or(Toggled::Mixed, Toggled::from);
    let row = row.role(Role::Switch).aria_label(label).aria_toggled(toggled).child(probe(id.to_string()));
    match enabled {
        true => keycap::focus::walked(row.cursor_pointer().on_click(|_e, _w, _cx| clicks::press()), &id),
        // Out of reach it takes no press, whatever its caller listens for.
        false => row.opacity(theme::DISABLED).child(div().absolute().inset_0().occlude()),
    }
}

/// How far switch `id`'s knob stands along its travel, in whole points, sliding on the tab pill's spring as it flips.
fn slid(id: &str, on: Option<bool>) -> (f32, motion::Shown) {
    let to = match on {
        Some(on) => f32::from(u8::from(on)),
        None => 0.5,
    };
    let shown = motion::eased(&format!("switch:{id}"), to, motion::GRAB, motion::LIVELY);
    ((theme::SWITCH_TRAVEL * shown.at).round(), shown)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn a_flipped_switch_slides_its_knob_a_little_past_its_end_then_rests_on_it() {
        let (t0, travel) = (Instant::now(), theme::SWITCH_TRAVEL);
        let at = |ms: u64| {
            motion::hold(Some(t0 + Duration::from_millis(ms)));
            slid("switch-test", Some(true)).0
        };
        motion::hold(Some(t0));
        assert_eq!(slid("switch-test", Some(false)).0, 0.0, "first seen, it stands where it is");
        let path: Vec<f32> = (0..=60).map(|i| at(i * 8)).collect();
        assert_eq!(path[0], 0.0, "flipped, it sets off from where it stood");
        assert!(path[2] > 0.0 && path[2] < travel, "two frames in it is on its way: {}", path[2]);
        assert!(path.iter().any(|x| *x > travel), "the spring carries it past its end");
        assert_eq!(at(1000), travel);
        assert!(path.iter().all(|x| x.fract() == 0.0), "every place a whole point");
        // Twin: a switch seen first on stands there at once, with nothing to slide.
        assert_eq!(slid("switch-test-on", Some(true)).0, travel);
        // A switch over photos standing apart rests halfway, a whole point.
        assert_eq!(slid("switch-test-mixed", None).0, (travel / 2.0).round());
        motion::hold(None);
    }
}
