use super::*;
use std::time::{Duration, Instant};

fn ms(v: u64) -> Duration {
    Duration::from_millis(v)
}

#[test]
fn a_bezier_runs_from_none_to_all_through_its_own_shape() {
    let shape = |c: Curve| match c {
        Curve::Bezier(a, b, c, d) => (a, b, c, d),
        Curve::Spring(_) => unreachable!(),
    };
    for c in [EASE_OUT, SINKING, RISING, EASE_OUT_BACK] {
        assert_eq!(bezier(shape(c), 0.0), 0.0);
        assert_eq!(bezier(shape(c), 1.0), 1.0);
    }
    // The symmetric curve halves at half time; x = t³ and y = 3t² − 2t³ on the press's curve, solved by hand.
    assert!((bezier(shape(Curve::Bezier(0.42, 0.0, 0.58, 1.0)), 0.5) - 0.5).abs() < 1e-4);
    let t = 0.1f32.cbrt();
    assert!((bezier(shape(SINKING), 0.1) - (3.0 * t * t - 2.0 * t * t * t)).abs() < 1e-4);
    // Twin: a curve that eases is off the straight line it would be without.
    assert!((bezier(shape(EASE_OUT), 0.5) - 0.5).abs() > 0.1, "ease-out is no straight line");
    let peak = (1..100).map(|i| bezier(shape(EASE_OUT_BACK), i as f32 / 100.0)).fold(0f32, f32::max);
    assert!(peak > 1.05, "ease-out-back passes its aim: {peak}");
}

#[test]
fn a_tween_sets_off_from_where_it_shows_and_arrives_on_its_pace() {
    let t0 = Instant::now();
    let mut v = Tween::at_rest(0.0);
    v.aim(1.0, ms(100), EASE_OUT, t0);
    let mid = v.at(t0 + ms(50));
    assert!(mid > 0.5 && mid < 1.0, "half the pace, more than half the way on ease-out: {mid}");
    assert!(v.moving(t0 + ms(99)));
    assert_eq!(v.at(t0 + ms(100)), 1.0);
    assert!(!v.moving(t0 + ms(100)));
    // Turned back midway, it leaves from where it showed: no jump.
    let mut back = Tween::at_rest(0.0);
    back.aim(1.0, ms(100), EASE_OUT, t0);
    let shown = back.at(t0 + ms(30));
    back.aim(0.0, ms(100), EASE_OUT, t0 + ms(30));
    assert_eq!(back.at(t0 + ms(30)), shown);
    // Twin: the same aim again restarts nothing.
    let before = back;
    back.aim(0.0, ms(100), EASE_OUT, t0 + ms(60));
    assert_eq!(back, before);
    // No pace lays it at once.
    back.aim(5.0, Duration::ZERO, EASE_OUT, t0 + ms(60));
    assert_eq!(back.at(t0 + ms(60)), 5.0);
}

#[test]
fn a_spring_overshoots_settles_and_keeps_its_speed_when_turned_back() {
    let t0 = Instant::now();
    let mut v = Tween::at_rest(0.0);
    v.aim(1.0, ms(220), LIVELY, t0);
    let peak = (0..60).map(|i| v.at(t0 + ms(i * 8))).fold(0f32, f32::max);
    assert!(peak > 1.0 && peak < 1.2, "lively passes its aim a little: {peak}");
    assert!(v.moving(t0 + ms(220)), "a spring runs on past its pace until it settles");
    assert!(!v.moving(t0 + ms(1000)));
    assert_eq!(v.at(t0 + ms(1000)), 1.0);
    // Turned back while rising fast, it keeps rising a moment before it comes back.
    let mut turned = Tween::at_rest(0.0);
    turned.aim(1.0, ms(220), LIVELY, t0);
    let at = turned.at(t0 + ms(30));
    turned.aim(0.0, ms(220), LIVELY, t0 + ms(30));
    assert!(turned.at(t0 + ms(38)) > at, "the speed it had carries on");
    // Twin: a Bézier turned back sets off from still, toward its new aim at once.
    let mut eased = Tween::at_rest(0.0);
    eased.aim(1.0, ms(220), EASE_OUT, t0);
    let at = eased.at(t0 + ms(30));
    eased.aim(0.0, ms(220), EASE_OUT, t0 + ms(30));
    assert!(eased.at(t0 + ms(38)) < at);
}

#[test]
fn a_pace_stills_under_reduce_motion_only_where_it_shows_a_change() {
    assert_eq!(PROGRESS.under(true), Duration::ZERO);
    assert_eq!(PROGRESS.under(false), ms(240));
    // Twin: what answers the hand keeps its pace.
    assert_eq!(PRESS.under(true), ms(100));
    assert_eq!(GRAB.under(true), ms(220));
}

#[test]
fn a_keyed_value_stands_where_first_seen_then_eases_on_the_held_clock() {
    let t0 = Instant::now();
    hold(Some(t0));
    let key = "motion-test-keyed";
    assert_eq!(eased(key, 0.3, HOLD, EASE_OUT), Shown { at: 0.3, moving: false }, "first seen, it stands at its aim");
    let set_off = eased(key, 1.0, HOLD, EASE_OUT);
    assert_eq!(set_off.at, 0.3, "the clock held, it has not left");
    assert!(set_off.moving && set_off.frames().is_some());
    hold(Some(t0 + ms(70)));
    let mid = eased(key, 1.0, HOLD, EASE_OUT).at;
    assert!(mid > 0.3 && mid < 1.0, "{mid}");
    hold(Some(t0 + ms(140)));
    let landed = eased(key, 1.0, HOLD, EASE_OUT);
    assert_eq!(landed, Shown { at: 1.0, moving: false });
    // Twin: another key keeps its own value.
    assert_eq!(eased("motion-test-other", 0.0, HOLD, EASE_OUT).at, 0.0);
    hold(None);
}

#[test]
fn a_firm_spring_never_passes_its_aim_and_both_settle_where_they_say() {
    let peak = |s: Spring| (0..4000).map(|k| s.value(k as f64 * 1e-3)).fold(f64::MIN, f64::max);
    let (firm, lively) = (Spring::of(0.42, 0.0), Spring::of(0.22, 0.38));
    assert!(peak(firm) <= 1.0 + 1e-12, "a critically damped spring never passes its aim");
    assert!(peak(lively) > 1.05, "twin: a lively one does: {}", peak(lively));
    for s in [firm, lively] {
        let settled = s.settled_after();
        assert!((s.value(settled) - 1.0).abs() < 2e-3, "{s:?} still moving at {settled}");
        assert!((s.value(settled * 0.5) - 1.0).abs() > 1e-3, "{s:?} settled long before it says");
    }
}

#[test]
fn a_sweep_goes_there_and_back_easing_at_both_ends() {
    assert_eq!(swept(0.0), 0.0);
    assert_eq!(swept(1.0), 1.0);
    assert!(swept(2.0).abs() < 1e-6, "back where it set off after two paces");
    assert!((swept(0.5) - 0.5).abs() < 1e-6 && (swept(1.5) - 0.5).abs() < 1e-6);
    // Twin: a straight triangle would stand at a quarter a quarter of the way; the cosine lingers near its end.
    assert!(swept(0.25) < 0.2, "{}", swept(0.25));
}
