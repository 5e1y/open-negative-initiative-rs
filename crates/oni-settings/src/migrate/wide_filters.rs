//! A photo stored before format 87 held its print filters, the C, M and Y that Temperature and Tint move, within ±1.5
//! stops, and its reading held them there: from format 87 they reach ±4, so an older photo's are held as it read them.

use super::chain::WIDE_FILTERS_VERSION;
use crate::PipelineSettings;
#[cfg(test)]
use crate::tone::Print;

/// The filters' reach before format 87, which an older photo's reading held them to.
pub(crate) const FORMER_FILTER_RANGE: (f32, f32) = (-1.5, 1.5);

/// `settings` of `version` with its filters held within their former reach.
pub fn caught_up(version: i64, mut settings: PipelineSettings) -> PipelineSettings {
    if version >= WIDE_FILTERS_VERSION {
        return settings;
    }
    let held = settings.print.filters().map(|f| f.clamp(FORMER_FILTER_RANGE.0, FORMER_FILTER_RANGE.1));
    settings.print.set_filters(held);
    settings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ConversionMode;

    #[test]
    fn an_older_photos_filters_are_held_within_their_former_reach_and_a_newer_ones_kept() {
        let mut s = PipelineSettings::rest(ConversionMode::Negative, true);
        s.print.set_filters([2.0, -0.4, -3.0]);
        assert_eq!(caught_up(WIDE_FILTERS_VERSION - 1, s.clone()).print.filters(), [1.5, -0.4, -1.5]);
        // Twin: a photo of format 87 keeps its filters past the former reach, within the new one.
        assert_eq!(caught_up(WIDE_FILTERS_VERSION, s.clone()).print.filters(), [2.0, -0.4, -3.0]);
        assert!(Print::FILTER_RANGE.1 > FORMER_FILTER_RANGE.1);
    }
}
