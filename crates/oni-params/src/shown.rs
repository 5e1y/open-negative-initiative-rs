//! A parameter as the photos open show it together: the value they share, or the lowest and highest of their own, read
//! alike over one photo or many; a hand's move on it reaches each photo from its own value.

use crate::control::{Fill, Slider, nearest};
use crate::{Automation, Param, Prefs};
use oni_core::auto::Modes;
use oni_core::{Command, Each};
use oni_settings::PipelineSettings;

/// A value the photos open share, or the lowest and highest of their own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shown<T> {
    Same(T),
    Mixed { lo: T, hi: T },
}

/// Whether two knob values read as one: a float's noise apart at most.
pub fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1e-6
}

impl<T: Copy + PartialOrd> Shown<T> {
    /// What `values` show together, two reading as one where `alike` holds; none for no value.
    pub fn over(values: impl IntoIterator<Item = T>, alike: impl Fn(T, T) -> bool) -> Option<Shown<T>> {
        let mut values = values.into_iter();
        let first = values.next()?;
        let (lo, hi) = values.fold((first, first), |(lo, hi), v| (if v < lo { v } else { lo }, if v > hi { v } else { hi }));
        Some(if alike(lo, hi) { Shown::Same(first) } else { Shown::Mixed { lo, hi } })
    }

    /// The value shared, none where the photos hold their own.
    pub fn same(self) -> Option<T> {
        match self {
            Shown::Same(v) => Some(v),
            Shown::Mixed { .. } => None,
        }
    }

    /// The value a hand's move counts from: the one shared, else the lowest.
    pub fn base(self) -> T {
        match self {
            Shown::Same(v) | Shown::Mixed { lo: v, .. } => v,
        }
    }

    pub fn map<U>(self, f: impl Fn(T) -> U) -> Shown<U> {
        match self {
            Shown::Same(v) => Shown::Same(f(v)),
            Shown::Mixed { lo, hi } => Shown::Mixed { lo: f(lo), hi: f(hi) },
        }
    }
}

/// The value every one of `values` holds, none where they differ or none is given.
pub fn shared<T: PartialEq>(values: impl IntoIterator<Item = T>) -> Option<T> {
    let mut values = values.into_iter();
    let first = values.next()?;
    values.all(|v| v == first).then_some(first)
}

impl Param {
    /// Its slider's value over the photos `open`.
    pub fn value_over(&self, open: &[&PipelineSettings]) -> Option<Shown<f32>> {
        let k = self.slider()?;
        Shown::over(open.iter().map(|s| k.knob.get(s)), near)
    }

    /// The option its choice stands on over the photos `open`.
    pub fn chosen_over(&self, open: &[&PipelineSettings]) -> Option<Shown<Option<&'static str>>> {
        let c = self.choice()?;
        Shown::over(open.iter().map(|s| (c.chosen)(s)), |a, b| a == b)
    }

    /// Its switch over the photos `open`.
    pub fn on_over(&self, open: &[&PipelineSettings]) -> Option<Shown<bool>> {
        let w = self.switch()?;
        Shown::over(open.iter().map(|s| (w.on)(s)), |a, b| a == b)
    }

    /// Whether the panel shows it: on any photo open.
    pub fn shown_over(&self, open: &[&PipelineSettings], prefs: Prefs) -> bool {
        open.iter().any(|s| (self.shown)(s, prefs))
    }

    /// Out of reach where the render leaves it out on every photo open.
    pub fn idle_over(&self, open: &[&PipelineSettings]) -> bool {
        open.iter().all(|s| (self.idle)(s))
    }

    /// Its slider's rest under `modes`, ticked only where the photos open share it.
    pub fn rest_over(&self, open: &[&PipelineSettings], modes: Modes) -> Option<f32> {
        Shown::over(open.iter().filter_map(|s| self.rest(s, modes)), near)?.same()
    }

    /// Whether a photo open stands off its rest.
    pub fn moved_over(&self, open: &[&PipelineSettings], modes: Modes) -> bool {
        open.iter().any(|s| self.moved(s, modes))
    }

    /// The label its row shows: the photos' own where they share it, else its plain one.
    pub fn label_over(&self, open: &[&PipelineSettings]) -> &'static str {
        shared(open.iter().map(|s| self.label_on(s))).unwrap_or(self.label)
    }

    /// What its track shows: the photos' own hues where they share them, else its slider's plain ones.
    pub fn lit_over(&self, open: &[&PipelineSettings]) -> Fill {
        shared(open.iter().map(|s| self.lit_on(s))).unwrap_or_else(|| self.slider().map_or(Fill::Level, Slider::lit))
    }

    /// What the panel says under it: the words every photo open tells alike.
    pub fn told_over(&self, open: &[&PipelineSettings]) -> Option<String> {
        let told = self.told?;
        shared(open.iter().map(|s| told(s))).flatten()
    }
}

/// Whether automation `a`'s key shows pressed: it serves every photo open and each stands on what it laid.
pub fn lit(a: &dyn Automation, open: &[&PipelineSettings]) -> bool {
    open.iter().all(|s| a.serves(s) && a.shown(s))
}

/// Whether automation `a`'s key is offered: a photo open it serves or stands on what it laid.
pub fn offered(a: &dyn Automation, open: &[&PipelineSettings]) -> bool {
    open.iter().any(|s| a.serves(s) || a.shown(s))
}

impl Slider {
    /// The photo among `open` a hand's move counts from: the one holding the lowest value, the first among equals.
    pub fn anchor<'a>(&self, open: &[&'a PipelineSettings]) -> Option<&'a PipelineSettings> {
        open.iter().copied().reduce(|a, b| if self.knob.get(b) < self.knob.get(a) { b } else { a })
    }

    /// The levels every photo open notches on alike, none where they slide freely or notch apart.
    pub fn levels_over(&self, open: &[&PipelineSettings]) -> Option<Vec<f32>> {
        shared(open.iter().map(|s| self.levels(s))).flatten()
    }

    /// `by` units of the readout's last digit, a notch on a notched slider, laid on each photo from its own value.
    pub fn stepped_on(&'static self, by: i32) -> Command {
        Command::Each(Each::new(move |_, s| self.knob.set(s, self.shown_steps(s, self.knob.get(s), by))))
    }

    /// A number typed over its readout laid on each photo where its own readout would write it, so all hold it.
    pub fn typed_on(&'static self, typed: &str) -> Command {
        let typed = typed.to_string();
        Command::Each(Each::new(move |_, s| {
            let v = self.knob.get(s);
            self.knob.set(s, self.typed(s, v, &self.readout(v, None), &typed))
        }))
    }

    /// A drag under `key` from `from` to `to`, stored values on `anchor`'s track, laid on each photo from its own value
    /// and renewed as the hand goes on: a free slider by the same distance, a notched one by the notches it crosses.
    pub fn dragged(&'static self, key: &'static str, anchor: &PipelineSettings, from: f32, to: f32) -> Command {
        let each = match self.levels(anchor) {
            Some(levels) => {
                let crossed = rank(&levels, to) as i64 - rank(&levels, from) as i64;
                Each::renewed(key, move |_, s| self.knob.set(s, self.notched(s, self.knob.get(s), crossed)))
            }
            None => Each::renewed(key, move |_, s| self.knob.set(s, self.knob.get(s) + (to - from))),
        };
        Command::Each(each)
    }

    /// `crossed` notches from `stored` on the photo `s`'s own levels, held at their ends.
    fn notched(&self, s: &PipelineSettings, stored: f32, crossed: i64) -> f32 {
        let Some(levels) = self.levels(s).filter(|l| !l.is_empty()) else { return stored };
        let at = (rank(&levels, stored) as i64 + crossed).clamp(0, levels.len() as i64 - 1);
        levels[at as usize]
    }
}

/// The place among `levels` of the one nearest `v`.
fn rank(levels: &[f32], v: f32) -> usize {
    let at = nearest(levels, v);
    levels.iter().position(|l| *l == at).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use oni_settings::ConversionMode;

    fn exposed(v: f32) -> PipelineSettings {
        let k = crate::get("lighting.exposure").and_then(Param::slider).expect("Exposure");
        k.knob.set(&PipelineSettings::rest(ConversionMode::default(), true), v)
    }

    #[test]
    fn photos_apart_read_their_span_and_photos_alike_one_value() {
        let p = crate::get("lighting.exposure").expect("Exposure");
        let (a, b) = (exposed(0.2), exposed(0.5));
        assert_eq!(p.value_over(&[&b, &a]), Some(Shown::Mixed { lo: 0.2, hi: 0.5 }));
        assert_eq!(p.value_over(&[&b, &a]).map(Shown::base), Some(0.2), "a move counts from the lowest");
        assert_eq!(p.value_over(&[&a]), Some(Shown::Same(0.2)), "one photo is a selection of one");
        // Twin: photos holding one value read it, never a span.
        assert_eq!(p.value_over(&[&a, &exposed(0.2)]), Some(Shown::Same(0.2)));
    }

    #[test]
    fn a_rest_is_ticked_only_where_the_photos_share_it() {
        let p = crate::get("lighting.exposure").expect("Exposure");
        let (a, b) = (exposed(0.2), exposed(0.5));
        let modes = Modes::current();
        assert_eq!(p.rest_over(&[&a, &b], modes), p.rest(&a, modes), "both rest alike");
        let digital = PipelineSettings::rest(ConversionMode::Digital, true);
        let apart = p.rest(&a, modes) != p.rest(&digital, modes);
        // Twin: photos resting apart tick none.
        assert!(!apart || p.rest_over(&[&a, &digital], modes).is_none());
    }

    #[test]
    fn a_drag_moves_each_photo_from_its_own_value() {
        let k = crate::get("lighting.exposure").and_then(Param::slider).expect("Exposure");
        let Command::Each(each) = k.dragged("drag", &exposed(0.2), 0.2, 0.5) else { panic!("an edit read off each photo") };
        let on = |v: f32| k.knob.get(&each.on("", &exposed(v)));
        assert!((on(0.2) - 0.5).abs() < 1e-6 && (on(0.5) - 0.8).abs() < 1e-6, "each moved 0.3: {} {}", on(0.2), on(0.5));
        // Twin: no photo takes the value the hand reached.
        assert!((on(0.5) - 0.5).abs() > 0.1);
    }

    #[test]
    fn a_number_typed_sets_every_photo_and_a_word_moves_none() {
        let k = crate::get("lighting.exposure").and_then(Param::slider).expect("Exposure");
        let on = |typed: &str, v: f32| {
            let Command::Each(each) = k.typed_on(typed) else { panic!("an edit read off each photo") };
            k.knob.get(&each.on("", &exposed(v)))
        };
        assert!((on("0.4", 0.2) - 0.4).abs() < 1e-6 && (on("0.4", 0.537) - 0.4).abs() < 1e-6, "{} {}", on("0.4", 0.2), on("0.4", 0.537));
        // Twins: a word leaves each value as it stands to the bit, off the readout's digits included.
        assert_eq!(on("warm", 0.537), 0.537);
        assert_ne!(on("0.4", 0.537), 0.537);
    }

    #[test]
    fn a_notched_drag_moves_each_photo_by_the_notches_it_crosses() {
        let k: &'static Slider = crate::get("film.grain").and_then(Param::slider).expect("Grain");
        let digital = PipelineSettings::rest(ConversionMode::Digital, true);
        let levels = k.levels(&digital).filter(|l| l.len() > 3).expect("a digital photo notches its grain");
        let at = |i: usize| k.knob.set(&digital, levels[i]);
        let Command::Each(each) = k.dragged("drag", &at(0), levels[0], levels[1]) else { panic!("an edit read off each photo") };
        assert_eq!(k.knob.get(&each.on("", &at(2))), levels[3], "one notch up from its own");
        // Twin: a distance laid would leave it between notches or on another.
        assert_ne!(k.knob.get(&each.on("", &at(2))), levels[2] + levels[1] - levels[0]);
    }

    #[test]
    fn a_key_lights_only_where_every_photo_stands_on_what_it_laid() {
        let a = crate::automations().find(|a| a.id() == "balance.soft").expect("Soft");
        let mut on = PipelineSettings::rest(ConversionMode::default(), true);
        on.balance_mode = Some(oni_core::balance::Auto::Soft);
        let off = PipelineSettings::rest(ConversionMode::default(), true);
        assert_eq!(lit(a, &[&on]), a.serves(&on) && a.shown(&on));
        // Twin: one photo on another choice lights none.
        assert!(!lit(a, &[&on, &off]) || a.shown(&off));
    }

    #[test]
    fn a_value_shared_reads_and_one_held_apart_reads_none() {
        assert_eq!(shared([1, 1, 1]), Some(1));
        // Twin: one apart, none shared.
        assert_eq!(shared([1, 2, 1]), None);
    }
}
