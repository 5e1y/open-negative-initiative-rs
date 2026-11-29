//! A photo stored before format 90 kept its key's correction with the warmth of the choice that laid it, dosed by its
//! Balance strength: the correction loses that warmth, and the photo shows its choice only where its share is the choice's.

use super::auto_mode::stored_strength;
use super::chain::AUTO_CHOICES_VERSION;
use crate::tone::Print;
use crate::PipelineSettings;
use serde_json::Value;

/// `settings` of `version`, its filters as they were, its choice shown where its filters are what that choice lays.
pub fn caught_up(version: i64, mut settings: PipelineSettings, stored: Option<&Value>) -> PipelineSettings {
    if version >= AUTO_CHOICES_VERSION {
        return settings;
    }
    let (Some(auto), Some(warmed)) = (settings.balance_mode, settings.balance_filters) else { return settings };
    let strength = stored_strength(stored);
    let shown = settings.print.filters() == warmed.map(|f| f * strength) && strength == auto.dose();
    let full = std::array::from_fn(|c| warmed[c] - Print::TEMPERATURE_AXIS[c] * auto.warmth());
    settings.balance_filters = Some(full);
    settings.balance_mode = shown.then_some(auto);
    // The choice lays its filters again from the correction, so they read back as exactly its own.
    if shown {
        settings.print.set_filters(auto.laid(full));
    }
    settings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::filter_balance::Auto;
    use crate::ConversionMode;
    use serde_json::json;

    fn pressed(auto: Auto, full: [f32; 3], strength: f32) -> PipelineSettings {
        let mut s = PipelineSettings::rest(ConversionMode::Negative, true);
        let warmed: [f32; 3] = std::array::from_fn(|c| full[c] + Print::TEMPERATURE_AXIS[c] * auto.warmth());
        s.balance_filters = Some(warmed);
        s.balance_mode = Some(auto);
        s.print.set_filters(warmed.map(|f| f * strength));
        s
    }

    #[test]
    fn each_choice_keeps_its_filters_and_shows_where_its_share_was_its_own() {
        let full = [0.31, -0.07, -0.24];
        let near = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-6);
        for (auto, strength) in [(Auto::Neutral, 1.0), (Auto::Soft, 0.5), (Auto::Warm, 1.0), (Auto::Cold, 1.0)] {
            let before = pressed(auto, full, strength);
            let after = caught_up(AUTO_CHOICES_VERSION - 1, before.clone(), Some(&json!({ "balanceStrength": strength })));
            assert_eq!(after.auto_balance_mode(), Some(auto), "{auto:?} shows itself");
            assert!(near(after.balance_filters.unwrap(), full), "{auto:?} keeps the key's correction without its warmth");
            assert!(near(after.print.filters(), before.print.filters()), "{auto:?} keeps the filters it laid");
        }
        // Twins: a strength the hand moved keeps its filters and shows no choice; a photo of this format keeps what it stored.
        let dosed = pressed(Auto::Neutral, full, 0.8);
        let after = caught_up(AUTO_CHOICES_VERSION - 1, dosed.clone(), Some(&json!({ "balanceStrength": 0.8 })));
        assert_eq!((after.auto_balance_mode(), after.print.filters()), (None, dosed.print.filters()));
        let warm = pressed(Auto::Warm, full, 1.0);
        assert_eq!(caught_up(AUTO_CHOICES_VERSION, warm.clone(), Some(&json!({}))), warm);
    }
}
