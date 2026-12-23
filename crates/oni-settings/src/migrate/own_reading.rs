//! Format 102 has a frame read itself where its whites stand on lights its reference does not keep: an older one's are read
//! off its whites, so no picture moves.

use super::chain::OWN_READING_VERSION;
use crate::PipelineSettings;
use crate::frame::{Lights, Whites};

/// `settings` of `version` with the lights its whites stand on, those of this format as stored.
pub(super) fn caught_up(version: i64, mut settings: PipelineSettings) -> PipelineSettings {
    if version < OWN_READING_VERSION
        && let Some(r) = settings.roll_reference.as_mut().filter(|r| r.whites == Whites::Extremes && r.lights.is_none())
    {
        r.lights = Some(Lights::At(r.white));
    }
    settings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::RollReference;

    #[test]
    fn whites_on_lights_never_kept_say_them() {
        let on = |whites| {
            let r = RollReference { black: [0.2; 3], white: [0.5, 0.6, 0.55], film: Some([0.3; 3]), whites, ..Default::default() };
            PipelineSettings { roll_reference: Some(r), ..Default::default() }
        };
        let read = |version, whites| caught_up(version, on(whites)).roll_reference.unwrap();
        let older = read(OWN_READING_VERSION - 1, Whites::Extremes);
        assert_eq!(older.lights, Some(Lights::At(older.white)));
        assert_eq!((crate::span::placed(older.clone()).white, older.unread()), (older.white, false), "the picture as it was");
        // Twins: a film's spans stand with no light, and one of this format waits on its reading.
        assert_eq!(read(OWN_READING_VERSION - 1, Whites::Film).lights, None);
        assert!(read(OWN_READING_VERSION, Whites::Extremes).unread());
    }
}
