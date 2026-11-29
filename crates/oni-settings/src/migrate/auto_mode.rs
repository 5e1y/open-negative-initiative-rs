//! A photo stored before format 88 kept no Auto White Balance choice: its filters are Auto Neutral's where they are
//! exactly its key's correction at its Balance strength, Auto Natural's at half of it, else laid by hand (Manual).

use super::chain::AUTO_MODE_VERSION;
use crate::blocks::filter_balance::Auto;
use crate::PipelineSettings;

/// `settings` of `version` with the choice its filters show.
pub fn caught_up(version: i64, mut settings: PipelineSettings) -> PipelineSettings {
    if version >= AUTO_MODE_VERSION {
        return settings;
    }
    let laid = settings.balance_filters.is_some_and(|full| settings.print.filters() == full.map(|f| f * settings.balance_strength));
    settings.balance_mode = laid.then_some(if settings.balance_strength == Auto::Natural.dose() { Auto::Natural } else { Auto::Neutral });
    settings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ConversionMode;

    #[test]
    fn an_older_photo_shows_auto_neutral_where_its_filters_are_its_keys_and_manual_where_a_hand_moved_them() {
        let mut s = PipelineSettings::rest(ConversionMode::Negative, true);
        s.balance_filters = Some([0.3, -0.1, -0.2]);
        let keyed = s.dosed(0.67);
        assert_eq!(caught_up(AUTO_MODE_VERSION - 1, keyed.clone()).balance_mode, Some(Auto::Neutral));
        assert_eq!(caught_up(AUTO_MODE_VERSION - 1, s.dosed(0.5)).balance_mode, Some(Auto::Natural));
        // Twins: filters a hand moved, and a photo no key balanced, are Manual; a newer photo keeps what it stored.
        let mut moved = keyed.clone();
        moved.print.set_filters([0.3, -0.1, -0.1]);
        assert_eq!(caught_up(AUTO_MODE_VERSION - 1, moved).balance_mode, None);
        assert_eq!(caught_up(AUTO_MODE_VERSION - 1, PipelineSettings::rest(ConversionMode::Negative, true)).balance_mode, None);
        assert_eq!(caught_up(AUTO_MODE_VERSION, keyed).balance_mode, None);
    }
}
