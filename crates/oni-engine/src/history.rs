//! A step of the history as its menu names it.

use crate::fields::Field;
use oni_i18n::tr;

/// A step's name: its gesture's own, else the one slider an edit moved, as the panel names it, read on
/// the open frame when the step wrote it; an edit that moved several values keeps none.
pub fn step_name(step: &oni_library::history::Step, open: Option<&str>) -> Option<String> {
    if !step.label.is_empty() {
        return Some(step.label.clone());
    }
    let ends = |p: &str| Some((step.before.get(p)?, step.after.get(p)?));
    let (before, after) = open.and_then(ends).or_else(|| step.before.keys().find_map(|p| ends(p)))?;
    // C, M and Y read Temperature's and Tint's values: the step is named by the two it writes.
    let views = [Field::Cyan, Field::Magenta, Field::Yellow];
    let mut moved = Field::ALL.into_iter().filter(|f| !views.contains(f) && f.knob().get(before) != f.knob().get(after));
    match (moved.next(), moved.next()) {
        (Some(one), None) => Some(tr(one.spec().label).to_owned()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oni_library::history::{Settings, Step};
    use oni_settings::PipelineSettings;

    fn step(label: &str, moved: &[(Field, f32)]) -> Step {
        let before = PipelineSettings::default();
        let after = moved.iter().fold(before.clone(), |s, (f, by)| f.knob().set(&s, f.knob().get(&s) + by));
        let one = |s: PipelineSettings| Settings::from([("a".to_owned(), s)]);
        Step { before: one(before), after: one(after), label: label.into(), ..Step::default() }
    }

    #[test]
    fn an_edit_is_named_by_the_one_slider_it_moved() {
        assert_eq!(step_name(&step("", &[(Field::Exposure, 0.5)]), Some("a")).as_deref(), Some("Exposure"));
        assert_eq!(step_name(&step("", &[(Field::Temperature, 0.3)]), None).as_deref(), Some("Temperature"), "read off its one frame");
        assert_eq!(step_name(&step("Reset 2 photos", &[(Field::Exposure, 0.5)]), Some("a")).as_deref(), Some("Reset 2 photos"));
        // Twins: an edit that moved two values, or none, keeps no name.
        assert_eq!(step_name(&step("", &[(Field::Exposure, 0.5), (Field::Contrast, 0.2)]), Some("a")), None);
        assert_eq!(step_name(&step("", &[]), Some("a")), None);
    }
}
