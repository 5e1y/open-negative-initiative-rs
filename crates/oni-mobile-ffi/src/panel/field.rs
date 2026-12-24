//! Colour's square on the phone: Temperature across and Tint up as one point, the balance's keys as places on it. The
//! three parameters stay the engine's own, each stored and undone as on the desktop.

use super::*;

/// The square's id, and the parameters it stands for, in the panel's order.
pub(crate) const FIELD: &str = "colour.field";
const KEYS: &str = "colour.auto-balance";
/// The one the square is laid in place of.
pub(super) const FIRST: &str = KEYS;
const ACROSS: &str = "colour.temperature";
const UP: &str = "colour.tint";

/// The square's way from its centre is the value's root: a cast is a small move, so the middle holds most of the room.
const SPREAD: f32 = 2.0;
/// What parts two ticks of a ruler, every other one whole.
const TICK: f32 = 0.5;

/// The key each of the balance's others departs from: Soft halfway to Neutral, Warm and Cold either side of it.
const FROM: [(&str, &str); 4] = [
    ("balance.soft", "balance.original"),
    ("balance.neutral", "balance.soft"),
    ("balance.warm", "balance.neutral"),
    ("balance.cold", "balance.neutral"),
];

/// Whether parameter `id` is drawn by the square alone.
pub(super) fn holds(id: &str) -> bool {
    [KEYS, ACROSS, UP].contains(&id)
}

/// The panel's control moved with parameter `p`: the square for what it holds.
pub(super) fn shown_as(p: &Param, s: &PipelineSettings) -> (String, &'static str) {
    if holds(p.id) {
        (FIELD.to_string(), worded(oni_i18n::current(), p.block))
    } else {
        (p.id.to_string(), tr(p.label_on(s)))
    }
}

/// The slider of one of the square's two sides.
fn slider(id: &str) -> Done<&'static oni_params::control::Slider> {
    param(id)?.slider().ok_or_else(|| failed(tr("Not a slider.")))
}

/// Where a value lies along its side, from 0 to 1, its zero in the middle.
fn place(value: f32, (low, high): (f32, f32)) -> f32 {
    let end = if value < 0.0 { -low } else { high };
    0.5 + 0.5 * value.signum() * (value.abs() / end).min(1.0).powf(1.0 / SPREAD)
}

/// The value at `at` along a side: `place`'s inverse.
fn value(at: f32, (low, high): (f32, f32)) -> f32 {
    let off = (at.clamp(0.0, 1.0) - 0.5) * 2.0;
    let end = if off < 0.0 { -low } else { high };
    off.signum() * end * off.abs().powf(SPREAD)
}

/// One side of the square on `s`.
fn side(id: &str, s: &PipelineSettings) -> Option<Axis> {
    let (p, k) = (param(id).ok()?, slider(id).ok()?);
    let (stored, rest, span) = (k.knob.get(s), k.rest.of(k.knob, s, oni_core::auto::Modes::current()), k.track(s));
    let oni_params::control::Fill::Bipolar(low, high) = k.lit() else {
        return None;
    };
    let ticks = (span.1 / TICK).floor() as i32;
    Some(Axis {
        label: worded(oni_i18n::current(), p.label_on(s)).to_string(),
        at: place(k.shown(stored), span),
        readout: Readout::of(k, s, stored, rest, oni_i18n::current()),
        low: low.into(),
        high: high.into(),
        ticks: (-ticks..=ticks).map(|i| Tick { at: place(i as f32 * TICK, span), whole: i % 2 == 0 }).collect(),
    })
}

/// The square on `s`, departed where either side or a key stands off what a fresh frame of the roll holds.
pub(super) fn control(s: &PipelineSettings) -> Option<Control> {
    let fresh = oni_core::compare::reference(s);
    let keys = keys_on(param(KEYS).ok()?, s, &fresh);
    let moved = |id| slider(id).is_ok_and(|k| k.knob.get(s) != k.knob.get(&fresh));
    let departed = moved(ACROSS) || moved(UP) || keys.iter().any(|k| k.departed);
    let label = shown_as(param(KEYS).ok()?, s).1.to_string();
    Some(Control::Field {
        id: FIELD.to_string(),
        label,
        across: side(ACROSS, s)?,
        up: side(UP, s)?,
        keys,
        at_rest: !departed,
        departed,
    })
}

/// `s` with the square's point at `across`, `up`, both from 0 to 1.
fn laid(s: &PipelineSettings, across: f32, up: f32) -> Done<PipelineSettings> {
    let (x, y) = (slider(ACROSS)?, slider(UP)?);
    let warmed = x.knob.set(s, x.shown(value(across, x.track(s))));
    Ok(y.knob.set(&warmed, y.shown(value(up, y.track(s)))))
}

/// `s` with the square back on its rest: Original where the balance serves the photo, else each side's own.
pub(super) fn rested(s: &PipelineSettings) -> Done<PipelineSettings> {
    if oni_core::balance::automatic(s) {
        return Ok(oni_core::balance::original(s));
    }
    laid(s, 0.5, 0.5)
}

#[uniffi::export]
impl Core {
    /// The square's point at `across`, `up`, both from 0 to 1, one edit of the two sides, and the square as it now reads.
    pub fn set_field(&self, across: f32, up: f32) -> Done<Control> {
        let mut st = self.lock();
        let next = laid(st.settings(), across, up)?;
        st.store.apply(Command::Write(Box::new(next)));
        let read = control(st.settings()).ok_or_else(|| failed(tr("The slider is out of reach.")));
        let refused = st.store.failure.take();
        drop(st);
        self.draw();
        if let Some(why) = refused {
            self.screens.refuse(why);
        }
        read
    }

    /// Where each of the balance's keys lies on the open photo's square, the photo read once and nothing laid; a key
    /// that finds nothing to read is absent. It may wait on the reading: never asked on a thread a hand waits behind.
    pub fn field_places(&self) -> Done<Vec<Place>> {
        let (path, s) = {
            let st = self.lock();
            (st.path()?, st.settings().clone())
        };
        let (x, y) = (slider(ACROSS)?, slider(UP)?);
        let at = |k: &oni_params::control::Slider, s: &PipelineSettings| place(k.shown(k.knob.get(s)), k.track(s));
        let served = param(KEYS)?.automations.iter().filter(|a| a.serves(&s));
        Ok(served
            .filter_map(|a| {
                let on = a.lay(&a.read(&Reader, &path, &s)?, &s);
                let from = FROM.iter().find(|(key, _)| *key == a.id()).map(|(_, from)| from.to_string());
                Some(Place { key: a.id().to_string(), across: at(x, &on), up: at(y, &on), from })
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn negative() -> PipelineSettings {
        PipelineSettings { mode: oni_settings::ConversionMode::Negative, ..PipelineSettings::default() }
    }

    fn read(s: &PipelineSettings) -> (f32, f32, bool) {
        match control(s) {
            Some(Control::Field { across, up, departed, .. }) => (across.at, up.at, departed),
            _ => panic!("a square"),
        }
    }

    #[test]
    fn a_point_laid_reads_back_where_it_was_laid_and_moves_each_side_alone() {
        for (x, y) in [(0.5, 0.5), (0.0, 1.0), (0.31, 0.5), (0.72, 0.18), (1.0, 0.0)] {
            let (across, up, _) = read(&laid(&negative(), x, y).unwrap());
            assert!((across - x).abs() < 1e-3 && (up - y).abs() < 1e-3, "{x}, {y}: {across}, {up}");
        }
        // Twin: an even track would lay a quarter's way at a quarter of the end, not a sixteenth.
        let k = slider(ACROSS).unwrap();
        let quarter = k.knob.get(&laid(&negative(), 0.625, 0.5).unwrap());
        let end = k.track(&negative()).1;
        assert!((quarter - end / 16.0).abs() < 1e-3 && (quarter - end / 4.0).abs() > 0.1, "{quarter} of {end}");
    }

    #[test]
    fn a_hand_lets_the_choice_go_and_a_rest_takes_original_again() {
        let s = oni_core::balance::original(&negative());
        let moved = laid(&s, 0.7, 0.4).unwrap();
        assert_eq!(moved.balance_mode, None);
        let back = rested(&moved).unwrap();
        assert_eq!((back.print.filters(), back.balance_mode), (s.print.filters(), s.balance_mode));
        // Twin: the point brought to the middle by hand names no choice.
        assert_eq!(laid(&moved, 0.5, 0.5).unwrap().balance_mode, None);
    }

    #[test]
    fn its_rulers_run_to_both_ends_whole_every_other_tick() {
        let Some(Control::Field { across, .. }) = control(&negative()) else { panic!("a square") };
        let (first, last) = (across.ticks.first().unwrap(), across.ticks.last().unwrap());
        assert!(first.at.abs() < 1e-6 && (last.at - 1.0).abs() < 1e-6 && first.whole && last.whole);
        assert!(across.ticks.windows(2).all(|t| t[0].at < t[1].at && t[0].whole != t[1].whole));
        // Twin: the middle tick stands at the rest.
        assert_eq!(across.ticks[across.ticks.len() / 2].at, 0.5);
    }
}
