//! A photo stored before format 88 kept no Auto White Balance choice: its filters are Auto Neutral's where they are
//! exactly its key's correction at its Balance strength, Auto Soft's at half of it, else laid by hand.

use super::chain::AUTO_MODE_VERSION;
use crate::blocks::filter_balance::Auto;
use crate::PipelineSettings;
use serde_json::Value;

/// The share of its key's correction a photo stored before format 90 laid, its Balance strength.
pub(crate) fn stored_strength(stored: Option<&Value>) -> f32 {
    stored.and_then(|s| s.get("balanceStrength")).and_then(Value::as_f64).map_or(0.67, |k| k as f32)
}

/// `settings` of `version` with the choice its filters show.
pub fn caught_up(version: i64, mut settings: PipelineSettings, stored: Option<&Value>) -> PipelineSettings {
    if version >= AUTO_MODE_VERSION {
        return settings;
    }
    let strength = stored_strength(stored);
    let laid = settings.balance_filters.is_some_and(|full| settings.print.filters() == full.map(|f| f * strength));
    settings.balance_mode = laid.then_some(if strength == Auto::Soft.dose() { Auto::Soft } else { Auto::Neutral });
    settings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ConversionMode;
    use serde_json::json;

    #[test]
    fn an_older_photo_shows_auto_neutral_where_its_filters_are_its_keys_and_none_where_a_hand_moved_them() {
        let mut s = PipelineSettings::rest(ConversionMode::Negative, true);
        s.balance_filters = Some([0.3, -0.1, -0.2]);
        let at = |k: f32| PipelineSettings { print: { let mut p = s.print; p.set_filters([0.3, -0.1, -0.2].map(|f| f * k)); p }, ..s.clone() };
        let stored = |k: f32| json!({ "balanceStrength": k });
        let keyed = at(0.67);
        assert_eq!(caught_up(AUTO_MODE_VERSION - 1, keyed.clone(), Some(&stored(0.67))).balance_mode, Some(Auto::Neutral));
        assert_eq!(caught_up(AUTO_MODE_VERSION - 1, at(0.5), Some(&stored(0.5))).balance_mode, Some(Auto::Soft));
        assert_eq!(caught_up(AUTO_MODE_VERSION - 1, keyed.clone(), None).balance_mode, Some(Auto::Neutral), "no strength stored reads the rest's");
        // Twins: filters a hand moved, and a photo no key balanced, show none; a newer photo keeps what it stored.
        let mut moved = keyed.clone();
        moved.print.set_filters([0.3, -0.1, -0.1]);
        assert_eq!(caught_up(AUTO_MODE_VERSION - 1, moved, Some(&stored(0.67))).balance_mode, None);
        assert_eq!(caught_up(AUTO_MODE_VERSION - 1, PipelineSettings::rest(ConversionMode::Negative, true), None).balance_mode, None);
        assert_eq!(caught_up(AUTO_MODE_VERSION, keyed, Some(&stored(0.67))).balance_mode, None);
    }
}
