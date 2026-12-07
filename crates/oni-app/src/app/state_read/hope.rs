//! A load nothing counts, drawn as hope: never an empty bar, a climb, a leap near its end, a hold until it lands.

/// An opening shorter than this shows no bar: a decode kept on disk or in memory lands within it.
const HOPE_AFTER: std::time::Duration = std::time::Duration::from_millis(120);
/// How long a bar shown stays full once its photo has landed, so it is seen to end.
const FILLED: std::time::Duration = std::time::Duration::from_millis(250);
/// How long the bar climbs before it leaps toward its end.
const CLIMB: f64 = 0.3;

/// A load no one can count drawn as hope: from an eighth it climbs past half in `CLIMB`, then leaps to between 90 and
/// 99 % (`seed` picks where) and holds there until the work lands.
pub(super) fn hoped(elapsed: std::time::Duration, seed: u64) -> f32 {
    let t = (elapsed.as_secs_f64() / CLIMB).min(1.0);
    if t < 1.0 { (0.125 + 0.425 * (1.0 - (1.0 - t) * (1.0 - t))) as f32 } else { 0.9 + 0.09 * (seed % 1000) as f32 / 999.0 }
}

/// The opening's bar after it has lasted `opening`, `landed` that long ago once its decode is in: none for an opening
/// quicker than `HOPE_AFTER`, hope while it lasts, full for `FILLED` once it has landed.
pub(super) fn opening_hope(opening: std::time::Duration, landed: Option<std::time::Duration>, seed: u64) -> Option<f32> {
    match landed {
        _ if opening < HOPE_AFTER => None,
        None => Some(hoped(opening, seed)),
        Some(since) => (since < FILLED).then_some(1.0),
    }
}

impl super::State {
    /// The opening's bar: from its ask until its photo has landed and its decode is in, the photo asked first.
    pub(super) fn opening_bar(&self) -> Option<f32> {
        if let Some((path, since)) = self.asked_opening() {
            return opening_hope(since.elapsed(), None, seeded(&path));
        }
        let f = self.frame.as_ref().filter(|f| !f.failed)?;
        let opening = f.decoded_at.map_or(self.opened_at.elapsed(), |at| at.duration_since(self.opened_at));
        opening_hope(opening, f.decoded_at.map(|at| at.elapsed()), seeded(&f.path))
    }
}

/// A photo's own seed for its bar's hold: the same photo holds at the same place.
pub(super) fn seeded(path: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut h);
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn an_uncounted_load_climbs_leaps_near_its_end_and_holds_there() {
        let at = |ms: u64, seed: u64| hoped(Duration::from_millis(ms), seed);
        assert!(at(0, 7) > 0.1, "never an empty bar");
        let climb: Vec<f32> = (0..=300).step_by(20).map(|ms| at(ms, 7)).collect();
        assert!(climb.windows(2).all(|w| w[1] >= w[0]), "it climbs: {climb:?}");
        for seed in [0, 1, 499, 998, 999, 123_456_789] {
            let held = at(5000, seed);
            assert!((0.9..=0.99).contains(&held), "held at {held} for seed {seed}");
            assert_eq!(at(400, seed), held, "and holds there until the work lands");
        }
        // Twin: a bar that ran on to its end would read whole before the work landed.
        assert!(at(60_000, 999) < 1.0);
        assert_ne!(at(5000, 0), at(5000, 999), "photos hold at their own places");
    }

    #[test]
    fn the_opening_s_bar_shows_past_a_quick_decode_and_fills_as_it_ends() {
        let ms = Duration::from_millis;
        assert_eq!(opening_hope(ms(60), None, 3), None, "a decode kept lands before any bar");
        assert_eq!(opening_hope(ms(80), Some(ms(10)), 3), None, "and shows none once landed");
        assert!(opening_hope(ms(200), None, 3).is_some_and(|h| h > 0.1 && h < 1.0), "a cold decode shows hope");
        assert_eq!(opening_hope(ms(500), Some(ms(100)), 3), Some(1.0), "full as it lands");
        assert_eq!(opening_hope(ms(500), Some(ms(400)), 3), None, "twin: then gone");
    }
}
