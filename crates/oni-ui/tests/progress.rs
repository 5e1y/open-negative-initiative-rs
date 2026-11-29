//! The progress bar follows its work: its fill never passes the fraction it heads for and never steps back while the
//! work loads, whatever the steps it is handed.

/// Slint's named easings as cubic Béziers, (x1, y1, x2, y2).
fn bezier(easing: &str) -> Option<[f64; 4]> {
    Some(match easing {
        "linear" => [0.0, 0.0, 1.0, 1.0],
        "ease" => [0.25, 0.1, 0.25, 1.0],
        "ease-in" => [0.42, 0.0, 1.0, 1.0],
        "ease-out" => [0.0, 0.0, 0.58, 1.0],
        "ease-in-out" => [0.42, 0.0, 0.58, 1.0],
        "ease-out-back" => [0.34, 1.56, 0.64, 1.0],
        "ease-in-out-back" => [0.68, -0.6, 0.32, 1.6],
        _ => return None,
    })
}

/// The eased share at time share `t`, the curve's x solved by bisection.
fn eased([x1, y1, x2, y2]: [f64; 4], t: f64) -> f64 {
    let cubic = |a: f64, b: f64, s: f64| 3.0 * a * s * (1.0 - s) * (1.0 - s) + 3.0 * b * s * s * (1.0 - s) + s * s * s;
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..60 {
        let mid = (lo + hi) / 2.0;
        if cubic(x1, x2, mid) < t { lo = mid } else { hi = mid }
    }
    cubic(y1, y2, (lo + hi) / 2.0)
}

/// The fill drawn every millisecond as Slint animates it, each new target taken from the width shown, `steps` the
/// fractions handed to the bar every 100 ms: whether it ever passed the target it headed for or stepped back.
fn overshoots_or_recedes(curve: [f64; 4], duration_ms: f64, steps: &[f64]) -> bool {
    let (mut from, mut to, mut since, mut shown) = (steps[0], steps[0], f64::MAX, steps[0]);
    for ms in 0..(steps.len() * 100 + 1000) {
        if ms % 100 == 0 && ms / 100 < steps.len() {
            (from, to, since) = (shown, steps[ms / 100], 0.0);
        }
        let next = if since >= duration_ms { to } else { from + (to - from) * eased(curve, since / duration_ms) };
        if next > to + 1e-9 || next < shown - 1e-9 {
            return true;
        }
        (shown, since) = (next, since + 1.0);
    }
    false
}

/// The `animate width` the design system's Progress fills with: its easing and its duration's token.
fn progress_animation() -> (String, String) {
    let forms = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/ui/ds/forms.slint")).unwrap();
    let progress = forms.split("export component Progress").nth(1).expect("the Progress component");
    let line = progress.lines().find(|l| l.contains("animate width")).expect("its fill's animation");
    let field = |name: &str| line.split(&format!("{name}:")).nth(1).and_then(|r| r.split(';').next()).map(|v| v.trim().to_string()).unwrap();
    (field("easing"), field("duration"))
}

#[test]
fn the_progress_bar_never_passes_its_work_nor_steps_back() {
    let (easing, duration) = progress_animation();
    assert_eq!(duration, "Motion.progress", "a fixed time, no spring's");
    let curve = bezier(&easing).unwrap_or_else(|| panic!("an easing the check reads: {easing}"));
    // The hope a load shows: a climb every pulse, a leap near its end, a hold, then full.
    let hope = [0.125, 0.25, 0.4, 0.5, 0.55, 0.95, 0.95, 0.95, 1.0];
    assert!(!overshoots_or_recedes(curve, 240.0, &hope), "the bar on {easing} passed its work or stepped back");
    // Twin: the spring it had, ease-out-back, carries the fill past the fraction it heads for.
    assert!(overshoots_or_recedes(bezier("ease-out-back").unwrap(), 380.0, &hope));
}
